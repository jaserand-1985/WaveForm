# WaveForm: plan for the desktop app

Written 2026-12-08 by the agent that built the engine, for the Opus agent that builds the app. The owner asked:
"we need a UI for this, build a plan to make this have a nice UI with options (like turning off drop detection).
Rust. Will be handled by an Opus agent that I will start manually."

Read `HANDOFF.md` first (the whole project, its rules, where everything is). This file is only the app.

## 1. What it is

One window that does what `Make Videos.bat` does today, without typing: pick songs, pick a look, press Render,
watch it happen. Plus the options the owner asked for. The app draws nothing of the videos itself: the Python
engine in this folder does all of that, and the app drives it as a child process.

The owner is not a programmer in this role: they follow from a phone and send short notes. The app has to be
obvious without a manual. Their taste, from two days of notes on the visuals: clean, calm, nothing "too much",
detail where you look closely. Build the app to the same taste.

Not in scope: an editor for looks, a player, uploading to YouTube, a timeline. If the owner asks for one, it
is a new plan.

## 2. Decisions already made

| Question | Decision | Why |
|---|---|---|
| Language | Rust | The owner's choice. |
| Toolkit | `eframe`/`egui` | Rust only, quick to iterate, easy to theme, shows images, testable with screenshots. A native Win32 UI (the owner's FastTaskMgr route) is lighter but several times the work, and nothing here needs it: the app idles next to a renderer that uses the whole GPU. Check the current crate versions before starting (`cargo search eframe`); do not trust version numbers from memory. If egui turns out unable to give the look in section 5, say so before switching. |
| Engine link | child process, JSON lines | The engine already speaks it (section 3). No ports, no server. Since the Rust engine (2026-12-21) that process is `WaveForm.exe --engine <command>`. |
| Where it lives | `ui/` in this folder (a Cargo package), built to `WaveForm.exe` in the project root | The exe finds the engine beside itself. |
| Settings | the engine's `user.json`, written only through `stviz.api settings` | One place for settings, checked by the engine. The app keeps only its own window state (`ui/state.json` or `%LOCALAPPDATA%\WaveForm`). |
| Name | WaveForm | The folder's name. Working title: the owner may change it; keep it in one constant. |

## 3. The engine contract (`stviz/api.py`, tested by `tests/api_test.py`)

The app runs `WaveForm.exe --engine <command>` with the folder that has `config.toml` and `shaders\` as working
directory. The Python engine, its reference, answers the same to:

    .venv\Scripts\python.exe -m stviz.api <command>

Every line on stdout is one UTF-8 JSON object. Nothing else is written there. stderr is tracebacks: log it, never
parse it. Exit code 0 done, 1 could not start or a song failed, 2 the request was wrong (one
`{"event":"error","message":...}` says why, in words fit to show). Requests go in on stdin as one JSON object.

| Command | stdin | stdout |
|---|---|---|
| `info` | none | one object: `api`, `root`, `songs_dir`, `output_dir`, `songs[]`, `visuals[]`, `default`, `quality`, `qualities{}`, `estimate{}`, `settings{}`, `problems[]`, `free_bytes` (on the videos folder's drive) |
| `render` | a job | events, one per line (below) |
| `still` | `{"song", "look", "at", "width", "height", "out"}`, or `"items": [{"look", "at", "out"}]` for several pictures of one song in one process | `{"path", "look", "at"}` per picture (`"path": null` and a `message` when one fails) |
| `stills` | `still` requests, one JSON object a line, as they come, for any song (the app's picture lane) | each answered as `still` answers it, then `{"event":"batch"}`; a request that fails says `{"event":"error","message"}` first. The graphics and every scene compiled stay from one request to the next, and the song's analysis, cover and the pictures made of the cover while the song is the same; each is made again when the song's file, its drops (or a setting that changes its analysis), a shader or the size changes. While nothing is asked it gets ready (the graphics, then the scenes compiled one at a time); it reads stdin only when a line has come. The end of stdin ends it |
| `play` | first a look: `{"song", "item", "width", "height", "turn", "from"}`, with `item` as in `stills` (its `out` is not used) and `from` a picture's `at` word: the song starts there, 6 s before a drop. Then, twice a second and at each jump, where the song is: `{"turn", "at", "when", "playing"}`, `when` being the time of day (Unix seconds) it was `at`. A look with these three in place of `from` comes in where the song is. `{"stop": true}`: no pictures for now | `{"event":"ready","turn","at","seconds","opening","drops":[[start, end, main]],"climax","moments":{word: second}}` once a look is set up (`opening`: the seconds of the video before the song, with the owner's logo; `at` and `t` are below zero in it), then `{"event":"frame","turn","t","width","height"}` for each picture, followed by its width x height x 3 bytes of RGB, 0.1 s ahead of the song; `{"event":"error","turn","message"}` when a look cannot be drawn. `turn` counts looks and jumps, so the app knows a picture from before one. It ends with its standard input |
| `covers` | `{"out_dir", "size"}` | `{"title", "path"}` per song, then `{"event":"end","count"}` |
| `settings` | settings object | `{"saved", "settings"}`: user.json keeps what differs from config.toml (so a later default still arrives) and what was chosen before until it is changed back to the default, and the drops placed in the app; a quality or default look that no longer exists is let go; a videos folder in the songs folder is refused |
| `timeline` | `{"song", "points"}` | `{"title", "seconds", "level": [0..1], "hits": [[s, strength]], "found": [{"t", "main"}], "pinned", "source"}` |
| `colors` | `{"song"}`, or `{"song", "set": {...} \| null}` | what the song's colours start from (`cover`, `emblem`, `palettes`: five `#rrggbb` each), its own (`colors`, user.json `colors`) and the tested `lightness` per stop; with `set`, saves its own (`from`, `hue` -180..180, `vivid` 0..2, `stops`: five colours or null, `badge`, `react`: the song's own camera, kick_light, flash 0..2; `stviz.cover.tuning`) -> `{"saved", "colors"}`. A `still` item's `colors` draws it with colours not saved yet; its `drop_look`, `ring` and `drop_ring` draw it as a set |
| `encoders` | `{}` | `{"gpu": {"maker", "codec"} \| null}`: the graphics card encoder a render would use with `video.encoder` "gpu" (NVIDIA, AMD, Intel: the first whose test encode decodes right; a second or two) |
| `drops` | `{"song", "drops": [73.4, "113.0 soft"] \| null}` | `{"saved", "pinned", "source"}`: the song's list goes to user.json `drops` and wins over config.toml's; `[]` means no drops; null removes it |
| `audio` | `{"song", "start", "seconds", "out"}` | `{"path", "start", "seconds"}`: that stretch as a WAV (at most 900 s: the timing editor takes the whole song), to listen round a drop |
| `lyrics` | `{"song"}` and a change: `text`, `on`, `style`, `skip_parens`, `time`, `timing: {"lines"}` (a timing by hand), `forget_timing` | the song's lyrics as they stand: `lines`, `timed` (auto, hand, own or null), `timed_lines` (every line with `t0` or null, `words`, `end`, `check`), `written_lines`, `marked`, `before`, ... (the docstring of `stviz/api.py lyrics`) |

`info.songs[]`: `title`, `file`, `done` (has a video), `video` (its path or null), `look` (the saved look or
null: `main`, `drop`, `circle`, `palette`, `seed`), `drops` (the owner's list for the song or null).
`info.songs[].seconds`: the song's length (ffprobe, cached in `.cache/durations.json`). `info.estimate{quality}`:
`mb_per_s` and `render_x` (render seconds per second of music), for the summary before a render.
`info.visuals[]`: `id`, `title`, `kind` (`default`, `channel`, `world`, `pick`: new, shown in Pick only until approved, `legacy`), `family`, `rings`, `energy`.
They come sorted: the default, the other channel looks (default_v2, default_v3), the worlds, legacy last.
`info.problems[]`: plain sentences (ffmpeg missing, songs folder gone, no OpenGL). Not empty = nothing can render.

A job:

    {"songs": ["Sea of Glass", "Unseen"] | "all" | "new",
     "look": "random" | "default" | "<visual id>",
     "drop_look": "<visual id>",                               optional, with a "look": the one every drop switches to
     "parts": {"open": "<visual id>", ...},                    optional, with a "look": a story, the looks of the song's other parts
                                                               (open, build, break, last, end; docs/SCENES.md 1a)
     "colors": { ...as `colors` below saves them... },         optional, with a "look": in place of the song's own
     "redo": "skip" | "new" | "keep" | "part",
     "part": [70.0, 80.0],                                     with "redo": "part" only, and one song: from and to, in seconds of the song
     "quality": "draft" | "standard" | "high",
     "settings": { ...this run only, same shape as the settings object... }}

`redo` is about songs that already have a video: leave them, make them again with a new look, or make them again
exactly as they are (same worlds, rings, colors asked for and seed, today's engine). `look` other than random with `redo: "keep"` is
refused. `"part"` makes some seconds of the song's newest video again, with that video's look and quality and today's drops, lyrics,
settings and engine, and joins them to the rest of it, which is copied and not encoded again. The result is a new video beside the old
one. It goes without a `look` (`engine\src\pieces.rs`, `Film::mend`).

Events of `render`, in order:

    {"event":"plan","songs":[titles],"skipped":n,"quality":"high","need_bytes":n,"free_bytes":n,"output_dir":"..."}
    {"event":"song","index":1,"of":3,"title":"..."}
    {"event":"look","index":1,"title":"...","text":"ocean + ring spikes | colors from the cover | seed 0.5598 ...",
     "seconds":182.0,"drops":[[52.6,74.2],...],"rings":[52.6,...],"look":{"main","drop","circle","palette","seed","mood"}}
     with a "drop_look" `text` starts "ocean -> voltage on drops + ring spikes" and `look` has "drop_circle", the second
     look's ring; with "parts", `look` has them as "parts" ({"open": {"look", "circle"}}); with "colors", `look` has them as "appearance"
    {"event":"progress","index":1,"frame":812,"frames":10920,"fps":41.3,"eta_s":244.7}      at most 4 a second
    {"event":"done","index":1,"title":"...","path":"...mp4","seconds":265.1,"mb":512.3,"flash":1.4,"flash_over_s":0.0}
    {"event":"failed","index":1,"title":"...","message":"..."}
    {"event":"end","rendered":2,"skipped":0,"failed":1,"checks":0,"seconds":611.0}          always last

Between `song` and `look` the engine analyses the song: 10 to 20 seconds with no events. Show "Listening to the
song" there, not a frozen bar. `flash_over_s` above 0 means the video flashes more than three times a second for
that long: show a caution on that song ("flashes up to N a second; make it again with another look for a calmer
one").

To stop: kill the process and its children. The engine starts `ffmpeg` as a child, so use a Windows Job Object
(kill on close) or the stop is half done. Do not send Ctrl+C. What was made stays beside the videos in a folder,
`Song.part`, and the same job sent again goes on from there. If the song, its look or a setting that shows has changed
since, it begins again.

The settings object (all optional; anything else is refused with a sentence that names the key):

    {"songs_dir": "...", "output_dir": "...",
     "video":  {"quality": "high"},
     "timing": {"drops": true, "real_drums": false, "fade_in": 1.5, "fade_out": 3.0, "trim_silence": true},
     "react":  {"camera": 1.0, "kick_light": 1.0, "flash": 1.0},
     "look":   {"default": "emblem", "emblem_colors": "cover", "circle": true, "rings": {"clouds": "spikes"}, "title_pairing": false},
     "title":  {"show": "intro", "artist": "StaticTrapeze"}}

`settings` replaces `user.json` with exactly what it is given, so always send the whole object the app holds. An
empty object puts everything back to `config.toml`. `timing.drops: false` turns off drop
detection for every song (the app no longer offers it: drops are per song in the Drops sheet; it only offers to
turn it back on). `react` values are multipliers from 0 to 2.

If the app needs something the engine does not say, add it to `stviz/api.py`, its docstring, this section and
`tests/api_test.py` together. Do not read the engine's files (`looks.json`, sidecars, `config.toml`) from Rust.

## 4. How the app is put together

    ui/
      Cargo.toml
      src/main.rs        window, fonts, theme, single instance
      src/engine.rs      the child process: spawn, Job Object, a reader thread that turns lines into messages
      src/live.rs        the live preview's engine (`play`): its pictures wait here for the sound
      src/player.rs      a whole song in memory, played through waveOut, whose position is the song's clock
      src/model.rs       what the app knows: songs, visuals, settings, the queue, the run in progress
      src/sets.rs        sets and stories: looks, rings and colors under one name; sets.json has the ready-made ones
      src/theme.rs       every colour, size and radius in one place
      src/views/         songs.rs  looks.rs  live.rs  run.rs  settings.rs  problems.rs
      src/cache.rs       pictures on disk: covers and look stills, keyed and aged
      assets/            the app icon (icon.png, WaveForm.ico; tools\app_icon.py draws them, not the channel emblem), fonts if any are bundled

- The UI thread never waits for the engine. `engine.rs` owns the process and a thread per pipe; it sends typed
  messages over a channel and asks egui for a repaint. One render process at a time; `still` and `covers`
  requests queue behind each other in a second, low priority lane and are dropped when the song changes. The lane
  keeps a `stills` process from batch to batch and song to song, and a spare one ready beside it (the first starts
  with the engine, so it is ready by the time the song list is): another song asked for while the one at work is busy
  ends that one (and its batch), and the spare takes over. Stop, 90 s with nothing asked or a failure end them.
- The live preview (`views/live.rs`) has engines of its own, two at most: the one whose pictures show, and one that sets
  the next look up or waits with the song heard. The sound is the clock. Each time the window is drawn it takes the picture
  that belongs to what is heard, and leaves out those that are late. The engines go when a render starts, and after 90 s
  with nothing playing.
- No panic may take the window down while a render runs: no `unwrap` on anything that comes from the engine or
  the disk. A line that is not JSON is logged and skipped.
- The engine is the app's own exe. It works in `<exe folder>`, where `config.toml` and `shaders\` are; when they
  are not there, the problems view says so and offers a folder picker (stored in the app's own state).
- Pictures: `covers` once per start into the cache (it skips what is there). Look stills are made on demand,
  one at a time, 640x360, and kept on disk keyed by song title, visual id, moment and the modified time of
  `shaders/scenes/<id>.glsl`, so a changed shader gets a new picture and nothing else is redone. Another build of
  WaveForm has another engine, so it makes them all again.
- A render must survive the window being minimised, and closing the window while one runs asks first.

## 5. The design

One window, dark, 1180 x 760 at least, resizable. Three columns and a status line: what, how, go.

    +------------------------------------------------------------------------------------------+
    |  (emblem) WaveForm                                                         [ Settings ]  |
    +----------------------+--------------------------------------------+----------------------+
    | SONGS            38  | LOOK                                       | RENDER               |
    | [ search         ]   | (o) Fits each song  ( ) Default  ( ) Pick  | 3 songs, high        |
    | [x] cover Aetheria   |                                            | about 1.6 GB, 14 min |
    |     done . ocean     | +------+ +------+ +------+ +------+        | Already done:        |
    | [x] cover Unseen     | | v1   | | v2   | | v3   | |aurora|        | (o) skip ( ) again   |
    |     not made yet     | +------+ +------+ +------+ +------+        |     ( ) again, same  |
    | [ ] cover Velvet ... | +------+ +------+ +------+ +------+        |                      |
    |  ...                 | | blob | |bokeh | |clouds| |cubes |  ...   | [      Render      ] |
    |                      | +------+ +------+ +------+ +------+        |                      |
    |                      |                                            | Velvet Eclipse       |
    | [All] [Not made] [x] | +----------------------------------------+ | ocean, spikes ring   |
    | 3 selected           | |  the chosen look on the chosen song,   | | ########-----  61 %  |
    |                      | |  large      [ calm | groove | drop ]   | | 41 fps, 1:52 left    |
    |                      | +----------------------------------------+ | v Aetheria    4:12   |
    +----------------------+--------------------------------------------+----------------------+
    | Engine ready . 25 of 38 made . Output: ...\output                        [ Open folder ] |
    +------------------------------------------------------------------------------------------+

**Songs.** One row per song: cover (40 px, rounded), title, and one quiet line under it: "not made yet", or
"done" with the look it has. A tick box per row; click selects, shift-click a range. Search filters as you type.
Three small buttons: All, Not made (the common case, and what the app selects on start), None. The count of
selected songs is always visible.

**Look.** Four choices as a segmented control:
- *Fits each song*: the engine picks the world that suits each song's mood. The gallery is dimmed and says so.
- *Default*: the channel look. Shows the three versions side by side (default, v2, v3) and uses the one set in
  Settings.
- *Pick*: one look for every song selected. The gallery is live: tiles of every visual, the default looks first,
  legacy ones last under a thin "Legacy" heading. Each tile is that visual rendered on the first selected song
  (a still from the engine; a soft placeholder with the visual's name until it arrives). Selected tile: accent
  outline. The large picture under the gallery shows the selected look at three moments (calm, groove, drop).
  A look whose scene lists more than one ring (`info.visuals[].rings`: Clouds, Skyline, Gridrun, Ridgeline) gets a
  *Ring* row under it: Auto (the ring that suits each song's energy, picked when its video is made) or one of its
  rings, kept for that look in every video and picture (`look.rings`, `{visual id: style}`, also under Fits each
  song). A render takes its job's `look.rings` whole, so a song in the queue keeps the ring it was added with.
  Above the gallery a second row says which look it picks: *Look*, or *On drops*, another one that every drop switches to
  and back from (first tile: Same look). *Save as set…* keeps both, their rings and, if wished, the song's appearance.
- *Sets*: looks that go together under one name (`ui/src/sets.rs`): the ones saved here first, then the ready-made ones
  (`ui/src/sets.json`). A tile is the set before a drop on its left half and in it on its right half. A set's colors and
  reactions go over each song's own and into its job; they are not saved to the song.
- *Story*: a look for each part of the song, the ready-made ones and the ones saved here (sets with `parts`). A tile shows
  four parts: opening, verse, drop, last drop. In place of calm / groove / drop, a strip names the seven parts and the look of
  each; a click on one shows it large and turns the gallery into that part's looks (first tile: none of its own), and
  *Stories* turns it back. The large picture is that part's look alone at that part's moment, so stories share pictures.
With no song selected the gallery shows the last pictures it had, dimmed.

*Play.* A round Play on the large picture, and a click anywhere on it or Space: the song plays from 6 s before the drop or the
part shown (for calm and groove from that moment itself), and the look moves to it. From the very start of the bar it begins as the
video does, with the opening of the owner's logo, in which nothing is heard. Meanwhile the picture is as large as the
column allows with one row of the gallery left. On hover and while paused a bar at its foot shows the time, the song's loudness and its drops (diamonds, cyan; the climax of a
look that waits for one, violet); a click or a drag goes there. Calm, groove and drop, or a story's parts, jump. Another look,
ring, set or appearance is set up while the first plays on (after 0.4 s a tag says so) and fades in over 0.35 s once its
pictures are in time. × at the corner or Esc goes back to the still picture, and so does another song. A sheet over it, a
minimized window or a render pauses it; a render also takes Play away until it is done.

**Render.** A summary in words ("3 songs, high quality, about 1.6 GB, 14 min"), the question about songs that
already have a video (only when some are selected), one large Render button. While rendering the button is
Stop (asks once), and the panel shows the song in progress: title, the look the engine chose (the `text` of the
`look` event, shortened), a progress bar with percent, frames per second, time left for the song and for the
whole batch; under it the finished songs, newest first, each with its duration, a caution mark when it flashes,
and on click: Play (the system's player) and Show in folder. Failed songs show the engine's message.
When everything is done: a quiet "Done. 3 videos in ...\output" and Open folder. No modal dialogs for success.

The Render column also holds the two settings a render is usually started with: Quality (Draft / Standard / High, each
with its size and frame rate from `info.qualities` on hover; `video.quality`) and where the videos go (Change…;
`output_dir`). Its rows stay in place while a render runs, so Render and Stop do not move.

The render queue: Add to the queue keeps each song with the look, redo, quality and the settings object of that
moment (`model::Queued`, folders left out); Render makes one engine `render` job per song with those as the job's
`look`, `redo`, `quality` and `settings`, in turn, and songs added meanwhile follow. Stop puts the unfinished song
back at the front, with how far it got (`model::Left`); taking it out of the queue takes the unfinished video away. The queue is kept in the app's saved state (`Saved.queue`). A song can be in it more than once
(Add another: a video in another style). Update in queue changes the last one added; an entry after another of the
same song, or added while that song is being made, goes with redo "new", so it is made beside the first, not
skipped (`App::second_video`). The Look column and its pictures stay
usable during a render.

Songs and folders dropped on the window are added to the setting `added_songs` (a list of song files, read where
they are); `info` lists them beside the songs folder's with `"added": true` (the folder's song wins a shared title;
a file in the videos folder is left out), and a songs folder that does not exist is then no problem. Right-click
takes one off the list; Settings takes them all off.

Drops are on or off per song, in the Drops sheet ("Drops in this song"): off saves an empty list for the song.

**Settings** (a sheet that slides over the right two columns; changes are saved at once, no OK button):

| Group | Control | Setting |
|---|---|---|
| Reactions | Camera movement, Kick brightness, Drop flash: three sliders 0 to 200 %, a mark at 100 %, double click resets | `react.camera`, `react.kick_light`, `react.flash` |
| The default look | which version "Default" means (three tiles); its colours: From each cover / The channel's own | `look.default`, `look.emblem_colors` |
| The picture | Ring round the cover (toggle); Title card: at the start (a song sung within its first 5 s has it at the end, after the last line) / always / never; artist name | `look.circle`, `title.show`, `title.artist` |
| Glass logo | Its picture as it stands (a PNG with a clear background; Choose, Remove; why one cannot be used), then Opening, Circles, Ending and Colors, each on until switched off | `logo.picture`, `logo.opening`, `logo.circle`, `logo.credits`, `logo.recolor` |
| Drums | Real drums: the download of its model, then the switch (`drums` command: `ready`, `to_fetch`; `"fetch": true` downloads) | `timing.real_drums` |
| Start and end | Fade in, Fade out (seconds). The silent tail is cut by the engine, no switch (`timing.trim_silence` in config.toml) | `timing.fade_in`, `timing.fade_out` |
| Encoding | Encoded on: CPU / Graphics card, and what this PC has (the engine's `encoders`, asked the first time Settings open: "This PC's: AMD", none, or looking) | `video.encoder` (`cpu`, `gpu`) |
| Songs and videos | Songs come from, Videos go to, each with Change… and Open; the songs dropped on the window, with Take them off the list | `songs_dir`, `output_dir`, `added_songs` |
| | Reset everything to the defaults | `settings {}` |

**Problems.** When `info.problems` is not empty the window shows only that: each sentence, as the engine wrote
it, and a Try again button. Same view when the engine is not found.

**Look and feel.**
- Colours from the channel's emblem: background `#070B14`, panels `#0E1422`, raised `#151D30`, hairlines
  `#222C44`, text `#E8ECF6`, quiet text `#8B95AD`, accent violet `#D16BF1`, accent cyan `#17DEE0`, caution
  `#F2B544`, error `#F2647A`. The accent is used sparingly: the primary button, the selected tile, the progress
  bar (a violet to cyan gradient), focus rings. Nothing else is coloured.
- Type: Segoe UI Variable (what Windows 11 has), 14 px body, 12 px quiet lines, 20 px semibold headings. Never
  all capitals except the three column labels, which are small and letter-spaced.
- Shape: 8 px grid, 10 px corner radius on panels and tiles, 6 px on controls, 1 px hairlines, no drop shadows
  except a soft glow under the selected tile and the primary button.
- Motion: 120 ms eases on hover and selection, a slow shimmer on placeholders, the progress bar moves smoothly
  between events. Nothing bounces.
- Every control has hover, pressed, focused and disabled states, works from the keyboard (Tab order, Space,
  Enter; Ctrl+A in the list, Ctrl+F for search, Esc closes the sheet), and has a tooltip where its name is not
  enough.
- Words are plain and short, the engine's vocabulary where the owner knows it: look, ring, drop, kick.

**Drops** (added 2026-12-08 on the owner's note: "manual drop (hard and soft) placement on a nice timeline"). A sheet
like Settings, opened with Edit… beside the Drops switch in the Look column (it was in the header), for one song at a time (song picker, previous and next). The song's
loudness as a mirrored waveform, a time ruler, the hard hits as small ticks, the drops as markers: a main drop
(violet, filled head: the ring and the flash), a soft drop (cyan, hollow head: the flash only) and a climax (a violet diamond
with a white edge: a main drop, and the one Phoenix Rising's bird is born on; a second one, born again). The finder's drops
that are not in the list show as faint dashed lines. Click adds a main drop, drag moves one (it settles on the
nearest hard hit within 0.12 s; Alt places it freely), right-click switches main and soft, Delete removes, arrows
nudge by 0.01 s (Shift 0.1 s). Wheel zooms round the pointer, Shift+wheel or the strip under it moves. Listen (Space)
plays from 3 s before the selected drop for 8 s, with a playhead. The clock reads like a player's (1:05.9). Every
change is saved at once (`drops`), into user.json, so config.toml's hand-written list stays as it is and an update
of the installed app keeps it; "Undo my list" goes back to config.toml's list or the finder.

**Lyric timing** (2026-12-10, the art director's design: `docs/LYRIC_TIMING_PLAN.md`, which is the reference). In the
Lyrics sheet, **Check the timing…** (or a click on a line) turns the sheet into the editor: the lines as a lyrics
screen, the sung one lit word by word, the song bar under them, buttons that name their keys. Enter sets the selected
line at the playhead, ←/→ trim it, R clears a doubt, N goes to the next, Tap through times a whole song. The whole
song is played from memory through waveOut (`ui/src/player.rs`). Saves go through the writer's line as
`lyrics {"timing"}` a second after the last change.

Colours (2026-12-11, the owner: "to be able to tune the color pallete in the visuals, maybe add that to the bar next
to drops and lyrics buttons", then "Both" for swap-and-sliders and each colour by hand, built without a designer):
**Colours…** in the Look column's song row opens a sheet over both columns (`views/colors.rs`): the chosen look on
the song at a moment on the left, on the right where the colours start from (the cover, WaveForm's, the 16
palettes, each as five chips; the look's own is the one outlined while the song has none), Hue and Vividness, and
the five colours in a row (each a colour picker; one picked shows "× ", which lets it follow again). Saved 350 ms
after a change has settled; the still lane draws the picture with those colours (`StillItem.colors`), and the Look
column asks only for that picture while the sheet is open. `ui/src/colors.rs` repeats the engine's arithmetic for
the chips; `tests/api_test.py` and its tests share one example. A colour picked brighter than the looks were made
for (Oklab lightness 0.12 over the stop's, or a background over 0.30) is said in amber. Under the picture, "In the
middle of the Default looks" (the owner: "an option to replace the emblem with cover art, default waveform or
something else, off by default"): As in Settings, the song's cover, WaveForm's badge or a picture; it is the song's
own colours' `badge` (`cover.dress` disc), so it goes in the same save. Under that, "How this song's picture reacts"
(the owner: "'How the picture reacts' settings should also be allowed per song under 'colors' button fix spelling
lol", 2026-12-11): Settings' three sliders (`colors::REACTIONS`, `views::percent_slider`) in a row each, a mark at
Settings' value; as in Settings until moved, then the song's own (`react` in its colours: `cover.reacting` lays it over
Settings' in `pipeline` and in stills); "Use Settings'" or a double-click gives one back. The picture is made smaller
when the sheet is short (`BELOW_PICTURE`); `main.rs` `mod screen` checks it all shows at 1180x760 and clicks the
sliders. The app says "Colors" since (the owner's spelling).

Drops timeline (2026-12-11, the owner: "its not very intuitive the select a spot to play from, instead it
immediately places a drop when clicking on the graph"): a click sets the listening point (a dashed white line; Space
and Listen play from it when no drop is selected, and a click while a clip plays moves the sound there); a
double-click, D or Add drop places a main drop (D while it plays: where the song is).

Lyric timing: Leave out (Delete, or the button on the selected line) leaves a line out of the video, keeping its
time (the owner: a way to "delete" a line "if its way to short or has overlapping vocals"). The LRC lists it in an
`[out:3,7]` header (`lyrics.outs_of`); the video, the lit line, Tap through and Next skip it; Put back undoes it.

## 6. Order of work, and how to know each step is done

1. **Skeleton.** The window, the theme, `engine.rs`, `info` on start, the problems view. *Done when* the window
   lists 38 songs with "25 made", and renaming `.venv` shows the problems view instead of a crash.
2. **Songs.** List, covers, search, selection, the three buttons. *Done when* 38 covers show within three seconds
   of a second start and selection survives a search.
3. **Look.** The segmented control, the gallery with its cache, the large picture. *Done when* picking a song
   fills the gallery tile by tile without the window stalling, and a second visit is instant.
4. **Render.** Job, events, progress, Stop, the finished list. *Done when* a draft render of one song runs to the
   end from the app; Stop in the middle leaves no `ffmpeg.exe` or `python.exe` behind and the next render of that
   song works; a song that fails shows why and the batch goes on.
5. **Settings.** The sheet, saved through the engine. *Done when* turning Find drops off and rendering shows
   `"rings":[]` in the `look` event, and Reset puts `info.settings` back to what `config.toml` says.
6. **Finish.** Empty states, keyboard, tooltips, 100 / 125 / 150 % scaling, window icon, remembered window size,
   a release build copied to `WaveForm.exe` in the project root, a section in `README.md`.

Check each step by running the app and looking at it: screenshots at 100 % and 150 %, compared with section 5.
A step is not done because it compiles. `python tests\api_test.py` and `python tests\acceptance.py` must still
pass at the end (they test the engine; the app must not have needed to break it).

### Status (2026-12-08): every step built, each "done when" checked

| Step | How it was checked |
|---|---|
| 1 Skeleton | The window lists the 38 songs; with the engine's Python taken away it shows the problems view ("The engine was not found", Try again, Choose the engine folder), no crash. |
| 2 Songs | Covers from the cache; the list was on screen 1.9 s after a start. Selection is kept by title, so it survives a search. |
| 3 Look | The gallery fills tile by tile from one engine process per song (`still` with `items`); pictures are kept in `%LOCALAPPDATA%\WaveForm\stills`, so a second visit is instant. |
| 4 Render | Driven through the app's own buttons (UI Automation, in a temp copy with two synthetic songs, draft): Render made both videos; Stop asked once, left no python.exe or ffmpeg.exe, and the next render of that song worked and cleared its `.part.mp4`; a broken file showed why and the batch went on. Also `cargo test -- --ignored` in `ui\`. |
| 5 Settings | Find drops switched off in the app: user.json got `timing.drops: false` and both `look` events had `"rings":[]`. Reset made user.json `{}` and `info.settings` equal to config.toml. |
| 6 Finish | Screenshots at 100, 125 and 150 % (`WAVEFORM_ZOOM`), keyboard (Ctrl+F, Ctrl+A, Esc, Tab, Space/Enter), tooltips, window icon and size remembered, `WaveForm.exe` in the project folder (`build.ps1`), README section. |

Section 5, point by point, against the screenshots (agent's review; the owner's own look is still to come): the
window, columns, header and status line as drawn; songs (40 px rounded covers, quiet line, tick boxes, shift-click,
search, All / Not made / None, count, Not made selected on start); look (segmented control, Fits dims the gallery and
says so, Default shows the three versions, Pick shows every visual with Legacy under its heading, accent outline and
glow on the selected tile, the large picture at calm / groove / drop, the last pictures dimmed with no song selected);
render (summary in words, the question only when made songs are selected, Stop asks once, song in progress with look,
bar, percent, fps and time left for the song and the batch, finished list newest first with time, caution dot, Play and
Show in folder, failures with the engine's words, a quiet Done line with Open folder, no success dialogs); settings
(every row of the table; the default look as three tiles); look and feel (the plan's colours; the accent only on the
Render button, the selected tile, the progress bar, focus rings and, by its own design, the drop timeline's markers;
switches are light when on, not violet; Segoe UI Variable at 14 / 12 / 20; 10 px panels and tiles, 6 px controls).
Additions beyond the plan: the Drops sheet; the `estimate`, `timeline`, `drops` and `audio` engine commands.

## 7. Rules that hold for the whole project

They are in `HANDOFF.md` and `CLAUDE.md`; the ones the app can trip over:

- The songs folder (`songs_dir`) is read-only. The app shows it and reads it; it never writes, renames or deletes
  there, and a folder picker for it must not create folders.
- Never delete videos or looks. "Make again" is the engine's job; the app only asks for it.
- Rendering uses the whole GPU for minutes per song: never start a render the owner did not ask for, in the app
  or to test it. Test renders are draft quality, one short song, into a temp folder (see `tests/api_test.py`).
- Commits and releases only when the owner asks (2026-12-08 they asked for the public repository
  `rockenrooster/WaveForm` with releases and built-in updates).
