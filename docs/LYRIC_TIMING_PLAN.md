# Lyric timing: the plan

The art director's design for the Lyric Timing editor (2026-12-10), to be built exactly as written. It replaces
the editor in `ui/src/views/lyric_timing.rs` (not committed), which the owner turned down. The owner's ask: "a nice
intuitive interface so that users can time the lyrics themselves, under the lyric edit option".

Mockups, drawn at the app's size (1280 x 800). They are the target; where words here and a mockup differ, ask.

| File in `%TEMP%\claude\s\414048311167\scratchpad\timing_mockups\` | Shows |
|---|---|
| `01_lyrics_sheet.png` | The Lyrics sheet with the way in |
| `02_checking.png` | The editor: a song timed by listening, playing, a line to check selected |
| `03_tap_through.png` | Tap through, six lines done |
| `04_not_timed.png` | Lyrics with no times yet |
| `05_states_lines.png` | Every state of a line and of the song bar |
| `06_states_controls.png` | Every state of the buttons and the rows of words |
| `neon_harbor_demo.lrc` | The demo song's lyrics the mockups use (for the app's screenshots) |

`mock.py` one folder up draws them (`python mock.py <a 1280 x 800 screenshot of the app> <out folder>`).

## 1. The idea

- **The lyrics are the interface.** A large list of the song's lines that plays like a lyrics screen: the line being
  sung lights up, word by word. A line that lights at the wrong moment is seen at once. No waveform to read, no
  marks to drag, no paragraph of instructions: each button carries the name of its key.
- **Timing is set by ear.** One gesture fixes a line: press Enter the moment it starts. Earlier and Later trim it,
  and each trim plays the line again.
- **WaveForm says where to look.** Lines it is not sure of are marked amber, counted, and walked with one key.
- The common job (a few wrong lines in a song timed right) needs no mode. The rare job (a whole song by hand) is
  one mode, Tap through, built on the same gesture.

## 2. Where it lives

The Lyrics sheet stays as it was before the turned-down editor (its options, then the lines, read-only), with this
between the buttons row and the lines (`01_lyrics_sheet.png`):

- A `views::bright_button`: **Check the timing…** when lines have times, **Time them by hand…** when none has.
  Not shown when the song has no lines; disabled while the song is being timed by listening.
- Beside it, 14 pt on, 12 pt quiet text: `20 lines`, then when some are to check an amber dot (radius 4, `CAUTION`)
  and `3 to check` (semibold 12, `CAUTION`).
- The lines: 26 pt rows (amber dot centred 10 pt in, time right-aligned at 68 pt, words at 84 pt). A row has hover
  (`HOVER` fill, radius 6) and pressed (`PRESSED`) states and the pointing-hand cursor; a click opens the editor with
  that line selected. The button opens it on the first line to check, else the first line. It opens paused, the
  playhead at the selected line's play point (section 6).
- For a song timed by hand: status line `Your timing.`; **Time them again** gives way to **Forget my timing…**,
  which asks once like the Drops sheet's (the label becomes `Forget it?`) and then sends `forget_timing` (section 9).
  In the paste box, `Saved lyrics are timed again.` becomes `Saved lyrics are timed again: your timing goes.` in
  `CAUTION`.

The editor is a second view of the same sheet: it takes the sheet's whole inside (896 x 644 pt at 1280 x 800; it
must work at 796 x 604, the smallest window). **Done** (where Close is) or Esc goes back to the Lyrics sheet.

## 3. What the user does

**A few wrong lines.** Open Lyrics, see `3 to check`, press Check the timing…. The first marked line is selected.
Space plays it: the line above is heard, then this one lights when its time comes. If that is when it is sung, press
R (It's right): the mark goes and the next marked line plays. If not, press Space again and Enter the moment it is
sung, or trim with ← and →. A line that is wrong and not marked: click it (it plays), then the same. Done. Every
change was saved as it was made.

**A whole song.** Select the line to start from, press Tap through. The song plays from the line above; press Enter
the moment each line starts. The list moves on by itself. A miss: Backspace takes the last line back and plays from
before it. Esc finishes; what was tapped is kept, and tapping can go on another day from any line.

**How a line is known to be right.** By watching it light as it is sung. An amber dot and two words at its right
say WaveForm doubts it; a cyan time says it was changed in this visit.

## 4. The view

Inside the sheet's 20 pt margin; `W`, `H` its width and height; y from the top. Colours are `theme.rs` names; `x·n`
means `x.gamma_multiply(n)`.

| Part | Place | What |
|---|---|---|
| Header | y 0 to 30 | `Timing` (semibold 20), 20 pt, then the sheet's own `‹` song picker `›`. Right: **Done** (30 high), and 12 pt left of it the save note (12 pt) |
| Row over the lines | y 38 to 64 | Left, 12 pt `QUIET`: how it was timed, `·`, the count (below). Right: amber dot, `3 to check` (semibold 12 `CAUTION`), 12 pt, **Next** `N` (26 high, 74 wide). In tap through the whole row is the banner |
| Lines | y 74 to H−98 | A vertical scroll area; rows `W−12` wide (the scroll bar's room) |
| Hairline | y H−94 | 1 pt `HAIRLINE`, full width |
| The song | y H−88 to H−44 | Clock, 72 wide: the playhead's time (semibold 14, `TEXT`, centre y+13) over the song's length (12 pt `QUIET`, centre y+32, `3:42`). Then the song bar to the right edge |
| Buttons | y H−36 to H | 36 high |

**A line** (34 high; `05_states_lines.png`):
- Background: none; hover `HOVER`; pressed `PRESSED`; selected `RAISED` with a 1 pt `VIOLET` outline. Radius 6, inset
  1 pt top and bottom. Cursor: pointing hand.
- Being sung: a `CYAN` bar, x 4 to 7, y 7 to 27, radius 1.5.
- To check: a `CAUTION` dot, radius 4, centre x 18; and its reason right-aligned 14 pt from the right edge, 12 pt
  `CAUTION`: `not heard clearly`, `timing looks odd` or `moved: check it`. Hover on either says why (section 6).
- Time: right-aligned at x 84, 12 pt, `1:04.52` (hundredths, cut not rounded); `QUIET`, or `CYAN` when it differs from
  what it was when the editor opened this song; `–` when the line has no time.
- Words: from x 100, 15 pt (new: `theme::LYRIC`). `TEXT·0.80`; `TEXT` when hovered. Being sung: each word `TEXT` once
  its start has passed and `QUIET` before; a line without word times is `TEXT` whole. In tap through, lines after
  the selected one are `QUIET·0.75`.
- Tap through, the selected line: at its right `when it starts` (12 pt `QUIET`) and the key box `Enter`.
- Between two lines with 6 s or more of no singing (from the upper line's end, or its start + 0.42 s a word + 0.6 s,
  to the lower line's start): a 22 pt row, at x 100, 12 pt `QUIET·0.7`: `13 s of music` (`1:01 of music` from a
  minute), then 10 pt on a 60 pt hairline. Not clickable.

**The song bar** (44 high): fill `BG`, 1 pt `HAIRLINE`, radius 6.
- The loudness, mirrored, one column a point, in the band y 4 to 31, coloured as the Drops timeline's
  (`accent_at(v²)·0.55`). Worked out by the app from the sound it holds (section 10), 2400 points.
- A lane of small bars, y 34 to 40, radius 2: one for each line with a time, from its start to its sung end (not
  past 0.4 s before the next line), at least 3 pt wide. `TEXT·0.38`; `CAUTION` to check; `CYAN` being sung; `VIOLET`
  and 3 pt taller (y 32 to 41) selected.
- The playhead: white, 1.5 pt, full height, a white dot of radius 3.5 at its top.
- Hover: pointing hand, a hairline (`WHITE·0.30`) and above the bar a box with the time there (`RAISED`, 1 pt
  `HAIRLINE_HOVER`, radius 5, 21 high, 12 pt `TEXT`).

**Buttons under the song** (`06_states_controls.png`). Plain buttons are the app's (`RAISED`, hover `HOVER` with
`HAIRLINE_HOVER`, pressed `PRESSED` with `VIOLET`, disabled faded), 12 pt, 36 high. The accent button is
`views::accent_button_sized` (36 high, 14 pt). A key box: 18 high, radius 4, 11 pt, as wide as its word + 10 (18 at
least), 8 pt from the label; on a plain button fill `BG`, 1 pt `HAIRLINE`, `QUIET` word; on the accent button a
`WHITE` 22 % wash and white word. Play and Pause carry a drawn triangle and two bars (shapes, not glyphs).

| From the left | Width | Then |
|---|---|---|
| **Play line** `Space` / **Pause** `Space` (accent) | 136 | 12 |
| `←` **Earlier** | 90 | 6 |
| **Later** `→` | 90 | 12 |
| **Starts now** `Enter` | 140 | 12 |
| **Ends now** `E` (0.1.0.57; It's right moved up beside **Next**, 100 wide, left of the count of lines to check) | 104 | |
| From the right: **Tap through** | 100 | 6 |
| **Undo** | 64 | |

In tap through: **Pause** `Space` (plain, 13 pt, 136; **Go on** when paused), 12, **Line starts now** `Enter`
(accent, 220), 12, **Back a line** `Backspace` (170); at the right **Finish** `Esc` (100). When no line has a time,
Tap through is the accent button (116 wide, 10 pt from Undo) and Play line is plain: one accent button at a time.

**Words.** Row over the lines, left: `Timed by listening` (automatic), `Your timing` (by hand), `From an LRC` (one
that was given, or the song file's own), or `Not timed yet`; then `  ·  20 lines`; then, as it applies,
`  ·  nothing to check` (the timing carries marks and none is left), `  ·  12 of 20 lines have a time`, or after
`Not timed yet`, 14 pt on:
`Press Tap through, then Enter the moment each line starts.` An automatic timing made before marks existed (answer
`marked: false`) adds `  ·  time them again to mark the doubtful lines`. Tap banner (26 high, radius 6, fill
`VIOLET·0.14`, 1 pt `VIOLET·0.75`): a `VIOLET` dot, `Tap through` (semibold 12), `Press` `Enter` `the moment each line
starts.`, and at the right `Next: line 7 of 20` (`QUIET`). Save note: `Saving…`, `Saved` (`QUIET`), or
`Not saved: <the engine's words>` (`ERROR`).

## 5. Every action

Keys work while the editor shows, no text box has the focus and no list is open. Read them before the widgets do
(`consume_key`), and give up a button's focus after a click, so Space and Enter never press a focused button.

| Action | Mouse | Key | Exactly |
|---|---|---|---|
| Play a line | click a line | | Selects it and plays from its play point (section 6), on to the song's end, where it pauses |
| Play / pause | Play line, Pause | Space | Playing: pauses. Paused: plays from the selected line's play point |
| Move in the song | click the song bar | | Plays from there. The selection stays |
| | drag on the song bar | | Silent while dragged, the playhead and the lit line follow; plays from where it is let go |
| Select | | ↑ ↓ | The line above, below. Playing: plays it. Paused: stays silent |
| Earlier, Later | the buttons | ← → | The selected line 0.1 s earlier or later. Shift (key or click): 0.5 s. Alt: the line and every line after it, by the same amount. Then, 0.35 s after the last press, it plays from 2 s before the line; if the song was paused before, it pauses again 2 s after the line's start |
| Starts now | the button | Enter | Only while playing. The selected line starts at the playhead − 0.06 s. The selection stays, the song plays on |
| Ends now | the button | E | Only while playing. The selected line has been sung at the playhead − 0.06 s, at least 0.3 s after its start and not past the next line in the video: the video keeps it on screen until then (1.5 s more when the next line is over 4 s later). Its words get times spread over it by length when they have none (the end is only kept with a time for every word). Its mark goes |
| It's right | the button (over the lines, beside Next) | R | Takes the mark off the selected line; selects the next line to check and plays it, if there is one |
| Next to check | Next | N | Selects the next line to check after the selected one (round to the top) and plays it |
| Undo | Undo | Ctrl+Z | Takes back the last change: times, word times and marks (a whole tap-through pass counts as one). 100 steps |
| Tap through | the button | | Section 7 |
| Leave | Done | Esc | Saves, stops the sound, back to the Lyrics sheet |

Hover texts. Play line: `Plays from just before the selected line`. Earlier / Later: `0.1 s earlier. Shift: 0.5 s.
Alt: this line and every line after it` (and `later`). Starts now: `The selected line starts at this moment of the
song`; disabled: `While the song plays`. It's right: `Its time is right: the mark goes`. Next: `The next line to
check`. Undo: `Ctrl+Z`. Tap through: `The song plays from the line above. Press Enter the moment each line starts,
one after another`. Back a line: `Takes the last line back and plays from before it`. Finish: `Stops tapping. What
you tapped is kept`. Done: `Esc`.

The list follows: when the lit line changes while playing, or the selection changes by a key or a button, that row
is scrolled to the middle, unless the list was scrolled by hand in the last 3 s.

## 6. The rules behind them

| Name | Value | |
|---|---|---|
| `PRE_ROLL_S` | 2.0 | Heard before a line |
| `TAP_PRE_ROLL_S` | 3.0 | Heard before the line above, in tap through |
| `TAP_LEAD_S` | 0.06 | Taken off every Enter: the key, the frame and the sound card are that late together, and the owner's verdicts say late is worse than early |
| `NUDGE_S`, `NUDGE_BIG_S` | 0.1, 0.5 | |
| `SAVE_AFTER_S` | 1.0 | After the last change |

- **Play point** of a line with a time `t`: `t − 2`. If it is to check: the start of the nearest line above that has
  a time, kept between `t − 10` and `t − 2` (a doubted line may be far off; the line above is the anchor). Of a line
  without a time: 2 s before the nearest timed line above, else 0. Never below 0.
- **Being sung**: the last line whose start has passed, until the next line starts; when the next line is more
  than 4 s after it has been sung, until 1.5 s after it has been sung (as the video clears the screen).
- **Setting a start** (Starts now, Earlier, Later, a tap), line `i` to `t`:
  1. It cannot go before the nearest timed line above + 0.05 s (nor past the song's end − 0.1 s): it stops there,
     and the row over the lines says, in place of its left text, `It cannot start before the line above.`
     (`CAUTION`, 3 s).
  2. Its word times and its end move with it. If it was marked `not heard clearly` or `timing looks odd`, they are
     dropped instead (they were guesses; the engine then spreads the words over the line).
  3. Its mark goes.
  4. Each timed line after it that would now start less than 0.05 s after the line before it is moved to where that
     line has been sung (its end, else start + 0.42 s a word + 0.6 s), words and end with it, and marked
     `moved: check it`. This runs down the list until a line is clear.

  With Alt, the lines after it move as far as line `i` did after rule 1 and keep their marks; rule 4 has nothing
  to do.
- **Marks**, and what hovering one says: `not heard clearly`: "WaveForm did not hear this line clearly: its time may
  be off". `timing looks odd`: "Sung too fast or too slow to be right, or on top of the line above". `moved: check
  it`: "A line set above it pushed it later". Marks are saved with the timing.

## 7. Tap through

- Start: the selected line is the first to tap. One undo step is taken. The song plays from 3 s before the nearest
  timed line above it (0 if none). The row over the lines becomes the banner, the buttons the tap row.
- Enter, or Line starts now: sets the selected line (section 6) and selects the next. After the last line the mode
  ends by itself and the song plays on.
- Backspace, or Back a line: the lines go back to how they were before the last tap, that line is selected again,
  and the song plays from 3 s before the line above it. Disabled before the first tap.
- Space: pause; again (Go on): plays from 3 s before the line above the selected one.
- A click on a line makes it the next to tap and plays from 3 s before the line above it. The song bar works as
  always. ←, →, R, N, Ctrl+Z do nothing.
- Esc, or Finish: the mode ends and the song pauses. A second Esc leaves the editor.

## 8. States

| State | What shows |
|---|---|
| Getting the song (about a second after the editor opens or the song changes) | In Play line's place a disabled `Getting the song…`; the song bar empty; lines can be read and selected |
| No sound (the engine could not cut the song, or no sound device) | Song bar: `The song cannot be played here`, clock `–`. Play line, Starts now, Tap through disabled. Row over the lines, in place of its left text, `CAUTION`: `The song cannot be played: <why>`. Earlier and Later still work, without playing |
| Paused / playing | Play line / Pause. Starts now only while playing |
| Dragging | The song bar's scrub (section 5): nothing else drags |
| Tap through | The banner, the tap row, later lines dimmed (`03_tap_through.png`) |
| Nothing timed | `04_not_timed.png` |
| Saving / saved / not saved | The note beside Done. A failed save is tried again at the next change and at Done |
| Undo | Disabled with nothing to take back |
| A song with no lyrics (chosen in the editor's song picker) | In the list's place, centred, `QUIET`: `No lyrics for this song. Done takes you back to give them.` Buttons disabled |

## 9. Saving, and the automatic timing

- The editor's lines are the truth while it shows a song. `SAVE_AFTER_S` after the last change, and at once at Done,
  a song change, the sheet closing and the app closing (`flush_saves`), it sends them all (`timing`, section 10).
  Answers to its own saves do not replace its lines.
- The first save by hand turns the song's timing into "by hand": WaveForm never times that song again on its own,
  not at a render, not when its rules change. What the timing was before (automatic, or an LRC that was given) is
  kept beside it, so **Forget my timing…** brings it back at once.
- Lines without a time are kept in the saved file and come back in the editor; they are not in the video.
- The song's written lyrics (pasted, or in its file) are never touched by the editor.

## 10. From the engine (`stviz/api.py lyrics`, `stviz/timing.py`, `stviz/lyrics.py`)

1. **Answer.** `"timed"` gains `"hand"` (an LRC with `[re:WaveForm, timed by hand]`; `"own"` stays for an LRC that
   was given). `"timed_lines"`: every line in song order, `{"t0": 8.12 | null, "text", "words": [..], "end": 11.24
   | null, "check": "unheard" | "odd" | "moved" | null}`; `t0` null is a line without a time. With no LRC file and
   written lyrics that are an LRC (the song's own), its lines. New: `"marked"` (the timing carries marks: false for an
   automatic one made under `RULES` < 3) and `"before"` (a kept earlier timing exists). `ui/src/model.rs`
   `TimedLine.t0` becomes `Option<f64>`, and it gains `check`.
2. **`"timing": {"lines": [the same shape]}`** saves a timing by hand: `lyrics/<title>.lrc` with `[re:WaveForm, timed
   by hand]`, a `[check:11 unheard,17 moved]` header (line numbers from 1 over all its lines), word times and the end
   when a line has as many word times as words, and `[--:--.--]text` for a line without a time (`parse_lrc` already
   skips both, so the video shows only timed lines). Before the first such save the LRC there (automatic or given)
   is moved to `lyrics/<title>.before.lrc`. `lyrics/<title>.txt` is not touched. Times must rise; else refused. A time
   without words in the file it replaces (`[01:19.20]`: the line before it goes then, in a silence for example) stays
   while that line is still the one before it and is over by then.
3. **`"forget_timing": true`**: the hand LRC becomes `<title>.lrc.old`; `<title>.before.lrc`, if there, becomes
   `<title>.lrc`. A `"text"` or `"skip_parens"` change also deletes `<title>.before.lrc`.
4. **Marks from listening** (`timing.time_lyrics`): the LRC it writes gets the `[check:…]` header; `RULES` becomes 3,
   so older automatic timings are made again when their video is. Start from this rule, for a line of `n` words of
   which `h` were heard before any placing: `unheard` when `h = 0`, or `h < n/2`, or its first word was neither heard
   nor placed by `place()`; `odd` when, after filling, it lasts under `0.15·n` s (`n ≥ 3`) or over `2n + 4` s, or
   starts under 0.3 s after the line above. Then measure it on the songs whose right and wrong lines are known (the
   ones behind the 56 to 99 % figures) and tune the numbers, in `timing.py` only, until the marks catch at least
   four in five wrong lines and mark at most one in seven right ones. Report what was reached.
5. **`audio`** keeps the 900 s limit (a whole song). The app sends `timing` and `forget_timing` through the writer's
   line (`engine.rs call`, `writes_user`), in order, so `flush_saves` waits for them.
6. `docs/UI_PLAN.md` sections 3 and 5 and `tests/api_test.py` change with it.

**Sound, in the app** (new `ui/src/player.rs`; no new crate: `windows-sys` `Win32_Media_Audio` is already on). The
editor asks the engine once for the whole song (`audio`, start 0, 900 s, into `cache::data_dir()\audio`), reads the
WAV into memory off the UI thread and deletes the file. `Player`: `play_from(t)`, `pause()`, `playing()`,
`position()`, `seconds()`, `level(points)`. It plays through `waveOutOpen` / `waveOutWrite` on the samples from `t`
on (`waveOutReset` first), and `position()` is `t` + `waveOutGetPosition` (`TIME_SAMPLES`): the sound's own clock,
not the app's. Seeking is instant and nothing is cut per play. If waveOut cannot be made to work, `PlaySoundW` with
`SND_MEMORY` on a header + the samples from `t`, the position from the clock, is the fallback: say so if taken. The
Drops sheet's sound stays as it is.

## 11. From the turned-down build

Keep: `audio`'s 900 s limit; `timed_lines` and `written_lines` in the answer and `Lyric.end` (extended as above);
`TimedLine`; the unit tests' idea (a moved line takes its words).

Drop: both strips and dragging marks on them; the sentence of instructions; a clip cut by ffmpeg for every play
(`play_lyrics_from`); the `timeline` request (10 to 20 s for a song never analysed); "Tap along" moving every later
line; the editor inside the sheet's body. And its way of saving, through `"text"`, which has three faults: it
deletes the lyrics pasted in the app (`<title>.txt`), it deletes the automatic timing, and lines without a time are
gone at the next load; nor did `flush_saves` send a change made just before the app closed.

## 12. Not in this build

Changing a line's words in the editor; setting word times by hand (a line's end came in 0.1.0.57: Ends now); removing a line's time; a tick
sound on each line; zoom. Each can come later without changing what is here.

## 13. Checks before it is called done

1. `python -m stviz.timing`, `python -m stviz.lyrics`, `tests\acceptance.py`, `tests\api_test.py` with new cases:
   a `timing` save leaves `<title>.txt` alone and makes `<title>.before.lrc` once; lines without a time and marks
   survive save and load; `parse_lrc` of that file gives only the timed lines; `forget_timing` brings the earlier
   timing back.
2. `cd ui; cargo test`, with tests for: a start stopped by the line above; a start past later lines moves and
   marks them; a marked line set by hand loses its word times; Alt moves the line and all after; a tap-through pass
   and Back a line; Undo of a pass in one step.
3. Screenshots at 1280 x 800 with the demo songs, beside the mockups: the Lyrics sheet (`01`), the editor with the
   playhead at 1:03.1 and line 11 selected (`02`), tap through with six lines done (`03`), lyrics with no times
   (`04`). A development aid like `WAVEFORM_SHEET=timing` with the playhead, the selected line and tap through given
   in the environment makes them; `neon_harbor_demo.lrc` is the demo song's timing. Places, sizes, colours and words
   must match; also one at 1180 x 760: nothing overlaps.
4. In the running app: hover and pressed show on every line and button; Space and Enter never press a focused
   button; the clock gains 10.0 s in 10 s of playing (within 0.1); a click on the song bar is heard at once; a change
   made and the app closed inside a second is there at the next start.
5. The numbers of 10.4, and that no video was rendered for any of this.
