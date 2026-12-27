# Handoff (2026-12-08, night: the app is built)

## The app (newest; read this first)

The owner asked: "implement the UI plan ... a self contained windows application ... public repo, releases, builtin
update handling", and mid-way "make sure we add options like manual drop (hard and soft) placement on a nice timeline".

- `ui\` is the app (Rust, eframe/egui 0.38), built as in `docs/UI_PLAN.md` sections 4 and 5, plus the Drops timeline
  (section 5, "Drops"). The engine gained `timeline`, `drops`, `audio`, batched `still` and song lengths in `info`
  (`stviz/api.py`, `tests/api_test.py`). Drops placed in the app go to `user.json` `drops` and win over config.toml.
- `config.toml` `songs_dir` is now `~/Videos/StaticTrapeze Youtube` (`config.load()` expands `~`), so the repository
  carries no personal path; the tools read settings through `config.load()`.
- Self-contained: `build.ps1` bundles the Windows embeddable Python 3.14.10, numpy, Pillow, moderngl and gyan.dev's
  ffmpeg 8.0.1 (pinned by SHA-256) into `runtime\`; `installer\WaveForm.iss` installs per user. Updates are FastTaskMgr
  Rust's pattern: a signed manifest per release (`keys\update-signing-private.pem`, git-ignored; the GitHub environment
  `release`, open only to `v*` tags, holds the same key as a secret), checked with WinHTTP and Windows' own crypto.
- Videos folder: `build.ps1` sets the installed copy's `output_dir` to `~/Videos/WaveForm` (owner's yes, 2026-12-09);
  this folder's `config.toml` keeps `output`. Settings → Folders → Videos folder changes either (`user.json`).
- Checks: `cd ui; cargo test` (unit tests), `cargo test -- --ignored` (renders, Stop, a failing song, through the app's
  engine link), `tests\api_test.py`, and screenshots taken with `WAVEFORM_SCREENSHOT=file.png` (see `ui\src\main.rs`).
- Not done: nothing was rendered for the owner ("stop all generation" still holds); the owner has not seen the app.


## Rust only (2026-12-22)

- The owner of this copy: "I'd rather not waste so much time making to renders with different engines. If Rust is good, lets
  just stick with it and improve as needed." The Python engine (`stviz\`), `tests\acceptance.py` and
  `engine\tests\parity_*.py` are retired: nothing is added to them or compared with them. They are still in the repository.
  On their last run (Phoenix included) all passed: 0.80 % of a frame's pixels differed at most, 0.031 % by more than 2 of 255.
- `engine\examples\look.rs` makes the pictures, whole-song numbers and timings that `stviz.preview` made, through the app's own
  drawing (`docs/SCENES.md`, sections 1b and 4). On a synthetic break it gives Phoenix the numbers Python gave.
- `engine\tests\every_scene.rs` compiles and draws every look and ring (26 s the first time, 3 s after), and `release.ps1` runs it before it builds.
- `cargo test -- --include-ignored` in `engine\` is the whole check. Without the last part a test of the video check had failed
  unseen since the sets (its look had no palette); fixed.
- Still Python: `tests\api_test.py` (it asks `WaveForm.exe` what the app asks), scripts in `tools\`, CI's `reference` job.
  `tools\drop_score.py` scores the Python drop finder only: before the Rust finder is changed it needs a Rust counterpart.

## Real drums (2026-12-26; not released)

- The user of this fork said "Start real drums": what moves on the drums in a picture must answer drum hits only, not hard notes or clicks. `[timing] real_drums`
  (Settings, Drums; off by default, so that every look and video stays as it was) puts the song's kicks, snares and toms in place of every sudden sound:
  `u_kick`, the rings, the tape and the `drums` and `kick` of a score. The beat and the drops are found in the whole sound as before.
  Without it a look's pulse is for deep hits only and a snare hardly ever shows; with it a snare or a high tom gives about half the light, and no push of the camera.
- `engine/src/separate.rs` is the drum network of Deezer's Spleeter (4 stems, MIT, code and weights) in plain Rust on the processor: about 2 s more for a
  four-minute song, no new library. Demucs is better known, but nobody grants a licence for its weights. The other three networks take
  four times as long and change about 4 % of the hits, so only the drum one is kept (39 MB of a download of 146 MB, in `%LOCALAPPDATA%\WaveForm\drums`).
  Its inner loop is written in the processor's own instructions: the compiler made it five times as slow in `WaveForm.exe` as in a small program. Time the real program.
- `engine/src/drums.rs` decides what is a drum: a sudden sound in the drums that is a large enough part of what is heard and rises out of what was there before.
  A soft one counts too, but it must rise out of nothing. What is over in a hundredth of a second is a click, or the knock some notes start with, and what has
  hardly anything below 2500 Hz is a hi-hat or a cymbal: they are left out on purpose. Its hits are kept for each song in
  `.cache/analysis-rs/drums-v3-*.json`: change the rule, change the number.
- The first rule (`f11de61`) missed soft drums and took clicks and hi-hats in quiet passages for drums; the user asked to "fix the Real Drums as needed" (2026-12-26).
  Measured with `WaveForm.exe` on 78 made-up songs whose drums are known, with 11,100 notes, clicks and hi-hats among them:

  | | Drums found | Other sounds taken for drums |
  |---|---|---|
  | First rule | 2698 of 3427 | 184 |
  | Now | 3064 of 3427 | 37 |
  | First rule, on the ten songs that nothing was chosen with (rooms with echo, voices, bells, knocks) | 295 of 512 | 24 |
  | Now, on the same ten | 363 of 512 | 18 |

  It misses drums of which the model leaves little or nothing (high toms, soft drums under other sounds) and some soft claps. What it still takes for a drum is
  mostly a click together with a hard marimba or string note.
- On seven real songs, listened to and not rendered: 48 soft hits more than with the first rule, 6 hi-hats and cymbals fewer, all others exactly as hard as before.
  Without real drums, about half of the strong hits the looks answer there are no drums.
- Tried and left out: looking further back for the quiet before a hit (9 more drums in the 78 songs for 3 more false ones); one limit of loudness for all hits (what
  it adds in the real songs does not come back in the bars around it, as drums do); the length of only what a hit adds (it drops hits that fall on the same beat
  of every bar).
- The finder of drops and kicks (`structure.rs`, `drops.rs`, `beats.rs`, `hits.rs`, `onsets.rs`) is unchanged.
- The user has not judged it on a song of their own yet.

## Five looks draw faster (2026-12-26; not released)

- The user of this fork asked what else could make WaveForm faster, and chose "Faster looks". Shapes that never change are now drawn once into a map
  (`"maps"`, `docs/SCENES.md` 1f) instead of being worked out hundreds of times a pixel. Milliseconds a frame, 2560x1440, 4 samples, RTX 2060 SUPER:

  | Look | before | now | what is on its map |
  |---|---|---|---|
  | Gargantua (`periapsis`) | 115 | 61 | the rock round the inlet |
  | Ocean | 92 | 63 | the numbers its noise is made of |
  | Phoenix Rising | 111 | 79 | the mountain |
  | Volcano | 51 | 29 | the mountain |
  | Shieldwall, on its hill (the first and the last act) | 110 | 74 | the hill |

- Same pictures: 0.3 of 255 apart on the average at most, 2.4 % of the points at most by more than 2, all along edges a ray only just meets; side by side at
  180 to 2160 rows nobody would tell which is which, and nine frames in a row flicker as much as before.
- The engine: a map may read `u_seed`; it is drawn again when a video with another seed comes (`Renderer::seed`). `u_map_size` is there for `map()` itself.
  A look takes about half a second longer to be ready.
- **These looks need the `WaveForm.exe` and `look.exe` built with them**: an older one cannot draw Ocean and gives the others the wrong seed.
- No gain, so left alone: Aurora, Aurora II (5 %), Clouds, Heartwood, Inscribed, Voltage. Nebula, Blob and Revolution have nothing that stands still. Fewer
  samples where the picture is even, and drawing small and enlarging, were tried and rejected: 1.0 to 1.17 times as fast, and visibly softer.

## First Light: solid models in WaveForm's own renderer (2026-12-26; not released)

- The user of this fork asked what 3D drawing inside WaveForm would take, had a ten-second test of it made in another engine (Bevy), and said
  "Build it in". Nothing was taken from Bevy: the OpenGL renderer draws models with depth and copies itself now, so the app needs nothing
  more to install and is no larger for it (20.2 MB). `docs/SCENES.md`, 1f, is how a look uses it.
- New: `engine/src/solid.rs` (shapes, which copies are seen and how fine), `flight.rs` (the way through the rings for a song, the sunrise, the
  ice), `tape.rs` (the whole song as a texture), `shaders/scenes/first_light.glsl`.
- The flight's tests run on seven made-up songs: the moon is always in the picture, also square and upright; the sun is hidden just before a
  drop and out just after it; nothing jumps; the eye never touches a rock.
- No real song has been rendered with it yet, and the user has not judged it: its role is `"pick"`.
- `docs/UNREAL_OR_WAVEFORM.md` says when a picture is worth Unreal. A song's footage can come in pieces, so that Unreal draws only its own parts (next section).
- Flashes have no limit any more ("Remove that limiter for flashes"). The app never held any back, it marked videos: now it only says so.
  Looks that were made calmer for the limit are as they were.

## Footage in pieces: Unreal for some parts of a song, WaveForm for the rest (2026-12-26; not released)

- The user of this fork wants the app to give Unreal only what Unreal draws best ("determine what to offload to Unreal"). A Story could have
  the look Footage in some parts already, but its file had to be as long as the song.
- `[footage]` in `user.json` holds a file, as before, or a list of `{"file", "at"}` (`footage::pieces`). `Footage` (`engine/src/footage.rs`) has a
  reader for each; which of them shows, and how far a dissolve is, comes from the moment alone (`there`, `come`).
- What is missing is judged by the frames in which the look is drawn (`stage::films`, from the story's cues), with the same function that picks
  the picture, so a video that starts has a picture everywhere. In the app's pictures and Play a moment without footage shows the film's leader.
- The app asks the `footage` command with the look that is chosen, which hears the song first: 1.5 s for 200 s of sound.
- Play opens the next piece a second before it comes (`Footage::ready`); a video waits for it.
- No real song has been made with pieces yet.

Codex reviewed it (2026-12-26). All seven findings held and are fixed, each with a test that fails on the old code:

- Judged at the rate of the quality chosen (`footage_in`): Draft could refuse what the app had passed.
- Frames show at their own times (`About::times`, read once with ffprobe, kept in `.cache/footage`). Before, an uneven file showed
  another frame after a jump than when played through.
- A late answer cannot undo a newer save, and no file can be chosen before the app knows where one is missing (`FootageRow`, `footage_told`).
  While a song's footage is being saved it cannot be changed again, whichever song is shown meanwhile (`App::footage_saving`): a change
  made of the list from before would undo that save.
- No video is made with two pieces on one of its frames. A dissolve is over before the piece that comes in ends.
- Jumping about in Play leaves no more files open than those that show and the one that comes next.
- The note beside a video tells which files are in which part after one was made again (`footage`, `footage_redone`; `docs/FOOTAGE.md`).

Still so: the note's drops and colors are those of the last part made again. The row judges by the Quality chosen beside Render, not by
the one that a song waits in the queue with. Codex also proposed a planner that lists the shots a song needs from Unreal, on top of `missing` and `score`.
It is not begun.

Three more reviews by Codex and one by Gemini (2026-12-26) found more. Fixed, with tests that fail on the old code:

- **Render and Close wait for a footage save.** Before, a render began after 30 s whatever was still being written, and closing gave up after 8.
  A file is judged beside the other saves and only then written in turn with them (`Engine::footage`: `check`, then `checked`). A run whose
  next song is being saved waits (`Run::waits`, `go_on_when_saved`), and so does a close (`close_when_saved`) and an update.
  **Close now** gives no promise either way. A save that failed is remembered (`App::footage_failed`): when that song's turn comes the queue
  stops, however many songs were made since, until its footage is chosen again or Render is pressed. Render then takes the footage from before
  for that one song (`Run::refused`), not for the others, and the queue keeps these marks when WaveForm is closed (`Saved::footage_failed`).
- A piece begins on the frame of a drop set to the same second: both are counted in whole thousandths (`Piece::frame`, `projection::frame_at`).
- Files cut without encoding, frames without a time, two at one time, .avi and .ts: `About::parse` asks the decoder where the file's own list
  does not do, `Roll::read` jumps only where ffmpeg finds a moment. A file that breaks off no longer shows an old frame for a missing one.
  ffmpeg's number of frames a second is not used for times: it says 600 of an .avi made by copying, and 25 of any bare stream.
  Even steps stand in for missing times only where all the known ones fit among them (`About::steps`).
- A failed question about footage says so and can be asked again. A clip or song written again within the same second is noticed
  (`cache::stamp`), and so is the setting for cutting off silence. An answer is about the files as they were when it was asked for
  (`FootageRow::sent` for a save), and none is given while an earlier save is not written (`STILL_SAVING`).
- Pieces of a song that is shorter now go one by one. Two on one frame matter only where somebody would see it. A part made again needs
  the footage of its own frames only (`Reel::drawn_for`).
- The first picture of a look that reads its past (`Stage::run_up`) has nothing of what was drawn before it.

Checked with `WaveForm.exe` built from these sources: every test of the engine and the app, the ignored ones too, and `tests/api_test.py`.
`a_clip_chosen_just_before_render_is_in_the_video` (the real engine, two songs in the queue, the picture of the video looked at) and
`odd_files_are_shown_right_after_a_jump` (11 kinds of file) are among them. Not tried: a real song, and a clip from Unreal.

What it does not do:

- The rows for the timeline, lyrics and colors, and Play, still go on after 30 s with the settings from before if a save hangs that long.
- A clip may end up to three pictures before the file says so, and its last picture stays for these.
- An .avi or .ts is slow in Play after a jump, for it is read from its beginning.

## Footage: the look that shows a video from another program (2026-12-24; not released)

- The owner of this copy, on videos that Unreal Engine draws: "Yes, plan it", then "Build it".
- `docs/FOOTAGE.md` is the whole of it: the look, the `footage` and `score` commands, and what a program that makes footage has to keep to.
- `engine/src/footage.rs` reads the file with one ffmpeg that runs ahead by three frames, and starts it again after a jump. Every frame
  comes through as in the file: at most 8 of 255 off at hard edges (the sampling of a half-float target), none off on average.
- The song's own post effects are off in this look: glow, vignette, grain, the flash of a drop and the darkening before one belong to the
  program that drew the picture. The glass logo's opening and ending lie over it as in every look.
- A video of it is made again when the file has changed (`made of.json` names it with its size and time), and `Make a part again` works.

## A part again, and a stopped render that goes on (2026-12-23; not released)

- The owner of this copy, asked whether WaveForm should render only the seconds that changed: yes.
- A video is made in a folder beside it, `Song.part`: the picture (`0.mp4`, in fragments of one block, so it can be read up to where it
  was cut off), the sound, the light of each frame (what the flash is counted from) and `made of.json`, which names all that the picture
  depends on. A render that finds the folder goes on after the last whole block if that is the same, and begins again if it is not.
  At the end ffmpeg joins the pieces without encoding them again (`engine/src/pieces.rs`).
- `"redo": "part"` (`Film::mend`) draws from the block before the first second to the block after the last one, and two seconds before and one
  after for the flash count and the check of the seams, then joins old, new and old. The other frames are the old video's own, bit for bit,
  and so is the sound. `flashes` in the `.look.json` holds the flash count along the video, so that a part changes only its own.
- `-copyts` belongs to the join: without it the picture moves by 21 ms against the sound.
- The seams: the light of the last old frame is compared with the same frame drawn now, in the flash count's grid. With nothing
  changed it is within 0.1 cd/m2 on average and 0.5 in any cell; with a calmer camera and flashes 3.5. From `SEAM` on (0.3 and 2) the
  app says where the picture jumps.
- Every look draws a frame from its time alone, so a part is what a whole render gives. One with `feedback` in its meta does not: it is made in
  one go, and a part of it is refused. No look that is offered has it.
- Ten seconds at 1440p with 4 samples took 96 s on an RTX 2060 SUPER, the whole song 27 minutes. Outside them every frame was the old
  one, at its own time, and the sound was the same to the last packet.
- A draft stopped at frame 5009 of 8279 went on from 4996. Beside one made in one go: 131 frames after that point encoded a little
  differently (46.6 dB and up), all others and the sound the same bit for bit.

## Shieldwall, a new look under Pick (2026-12-23; not released)

- The owner of this copy brought a rock song about the sons of Helaman (Alma 53, 56 to 58) and a written brief for its pictures, scene by
  scene. The look follows it. What they changed when they saw the first pictures:
  - "This is Ancient America we are talking about. They may have had mounds with walls for cities but I think of more wooded area in some
    places too": the brief's fortress of stone is a city of earth mounds, a bank with a timber wall and thatch now, and there are woods at
    the end of the plains, on the hill, under the ridge and all round the city.
  - "There are places I just don't know if that progress bar/torch works especially the wooded area with no horizon": the thread of light is
    there only where a horizon or the top of a wall carries it. In the gorge and in the woods a runner has the torch, and where the band
    stops the thread goes out with everything else.
- The brief wants film with real actors. WaveForm draws all it shows, so there are no close-ups of hands and eyes: the men are drawn figures, and the
  shield with a spark in its heart is what carries the story.
- `shaders/scenes/shieldwall.glsl` and `engine/src/muster.rs`; how it is made: `docs/SCENES.md`, section 1c. The colours are the owner's cover's, set
  by hand (deep teal, amber, ice), and the cover itself is not in the video.
- `look -- qa` on their song, all of it: flash 1.5 (3 at most), over 0, red 0, fog 0, dark 0.3 %, drop/x 1.44. Jump is 35: the brief asks
  for hard cuts, and they are where the music itself cuts. At 1440p with 4 samples on an RTX 2060 SUPER a frame takes 92 ms on average, from 42
  in the rain to 158 over the city: about half an hour for a song of four and a half minutes.
- Seen in 3 seeds, all 16 palettes, with a second song, and at full size: every act, every change from one to the next, and the ending.
- `look -- bench` times several moments at once now (`--at 24,60,drop`). One moment said nothing about a look with twelve places.
- Checks: four in `muster.rs` (a song is cut into its acts, each act counts from nothing to all of it, the music holds its breath before a drop
  only, and any song has a story, from an empty one to one with six drops); `the_acts_of_the_story_are_numbered_alike` holds the engine's names to
  the shader's.

## Inscribed, a new look under Pick (2026-12-23; not released)

- The owner of this copy asked for "cool options" for a Christian song about Captain Moroni (Alma 46). Of its cover they said it "has
  nothing to do with the song": it was "a torn garment or cloth that was raised from a staff or sword". Three looks were drawn as stills; the
  first ones, with a crowd and a city in them, were too much: "Not sure I need crowds and castles and stuff. I don't want it to distract
  from what [it] stands for. I would rather it be the focus." They took the second: the cloth fills the picture, nobody is in it, and the
  words of Alma 46:12 are painted on it. That is scripture, not the song's lyrics and not a title, so "no lyrics" stands.
- `shaders/scenes/inscribed.glsl` and `engine/src/quill.rs`; how it is made: `docs/SCENES.md`, section 1c. The writing is the song's clock:
  70 letters, each begun on a beat, about one a bar in a song of four minutes.
- The song's own colours are set by hand (night blue to linen gold), so nothing of the cover is in the video, not even its colours.
- New in the engine: `"hides": true` (`docs/SCENES.md`, section 1d). A look whose ribbons cover most of the picture marks those places first,
  and its full-screen pass is not run there. Here the sky behind the cloth took three quarters of a frame's time.
- `look -- qa` on the owner's song, all of it: flash 0.5 (3 at most), over 0, red 0.5, fog 0, jump 4.8, drop/x 2.79, dark 0.1 % (its first half
  second comes up out of the opening's dark). At 1440p with 4 samples on an RTX 2060 SUPER a frame takes 60 ms; one of Phoenix Rising's 118.
  Seen in 4 seeds, all 16 palettes and at full size: both big drops, the kicks after them, the night, the break and the ending.
- The whole-song draft showed what no still had: where a torn end folded over in the wind, the side that came to the front was black, a gap in
  the cloth for a few frames, dozens of times. It has the sun on it now, as it should: the sun is behind the cloth.
- In Play it holds 60 pictures a second at 640, 960 and 1280 wide, none late, from the first big drop on: asked of the engine as the app asks.
- They chose it ("I like number 2"), so their song was rendered with it in High, after two whole-song drafts: 14,285 frames at 1440p in 14
  minutes on an RTX 2060 SUPER. Flash 0.5; no letters but the painted words and the owner's logo; no still frame outside the fades; the sound
  3.433 s after the video's start, where the opening says it is. The four largest steps are the four drops, on their frames.
- The first High render had a bright jagged line in five creases, a fifth of a second each: the light just given to the torn end lit them as
  well. The check of places that change for a single frame found it. Fixed (`loose` in `ribbon()`) and rendered again; the first one is kept
  beside it. They have not given their verdict yet.
- Checks: `what_ribbons_hide_is_not_drawn`, five of `quill.rs`, and the letters and the rest at the end held to the shader
  (`a_scene_takes_as_many_rows_as_it_is_handed`).

## A new phoenix, of ribbons, and no titles (2026-12-23; not released)

- The bird of Phoenix Rising looked "more like a Phoenix Rooster" to the owner of this copy, beside the one on their song's cover: "I
  like the big wing span of yours but the flaming bird looks meaner", so "add best features of both". Its feathers need not be solid:
  "the layers and shape of them can add a lot and still allow you to 'project' light / beats through them". They saw three versions as
  stills (burning feathers, stained glass, clear glass), liked "the translucence of the wings more than the solid look", and took the
  mix that was drawn next: wings of glass that burn at their edges, all the rest solid fire. The mountain, the ball, the moon and the
  flight are as they were. How it is made: `docs/SCENES.md`, section 1c.
- **Ribbons** are new in the engine for it (`docs/SCENES.md`, section 1d). Points of light only add up, so nothing made of them can lie
  over anything else, and rows of feathers have to. A scene with `"ribbons": N` in its meta gets N strips drawn over its full-screen pass,
  each over the ones before it, with how much of each colour goes through (`shaders.rs`, `gpu.rs` `Blend::Glass`, `render.rs`,
  `shaders/post/add.glsl`). A look without them is drawn as before: 41 looks held against the engine before it, the same to the bit.
- `look -- qa` on the owner's song, all of it: flash 0, red 0, dark 0, fog 0, jump 1.2, drop/x 1.82. At 1440p with 4 samples on an RTX
  2060 SUPER a frame with the bird takes 116 ms, where the old bird took 105 beside it. Seen at full size and in consecutive frames:
  both births, the beats, the flight, the folding, the ending; in nine palettes, and mirrored.
- In Play it holds 60 pictures a second at 640, 960 and 1280 wide, none late: the birth and both drops, asked of the engine as the app asks.
- **No titles.** "Remember no lyrics or even song titles need to be shown": their Title card is on Never. That takes the title away from
  under the logo at the end as well. In Play it stayed there when it was switched off while a look was up; fixed (`Curtain::hang`).
- Checks: `light_shines_through_a_ribbon_on_what_is_behind_it`, `each_sub_frame_has_its_own_ribbons`, `a_title_that_is_switched_off_is_gone`.
- Their song was rendered with it in High, as they asked: 13,877 frames at 1440p in 23 minutes on an RTX 2060 SUPER, a whole-song draft
  before it. No flash at all; no letters in the title's corner or under the logo; no still frame outside the fades; the sound 3.150 s
  after the video's start, where the opening says it is. The two bursts are again the largest steps, on the frame of the drop. Held
  against the frames before and after them, the places that change most for a single frame are the wings' ends on a beat and the
  lightning: nothing pops. The video before it is kept beside it. They have not given their verdict yet.

## The owner's logo in glass, and a clock in every look (2026-12-22; not released)

- The owner of this copy gave their own logo (a still and an animation of it) and said where it goes: "it only appear at the beginning
  of each video then fade out for the video music to start. The only time I would want it to stay is if I do have a circle / sphere in
  the middle", and the animation "like the ending credits of each video". And: "always have a progress meter 'hidden' in plane view",
  "some how subtle and creative". `docs/ART_DIRECTION.md`, sections 4b and 4d.
- The logo's files are theirs and stay out of the repository (`private\`, git-ignored): the letters, the arm of its metronome, and a
  .json that says where the arm turns and where streaks of light flash (`engine/src/logo.rs`, `Parts`). Any PNG with a clear background
  works without the other two. The settings are `[logo]` in `config.toml`; the app has them in Settings, Glass logo.
- How it is made: `logo.rs` reads the parts, works out which way the glass slopes, and says what the logo does at each moment
  (`Show::at` -> `Now`). `render.rs` hands that to `composite.glsl`, which draws it last: the picture behind it, bent and out of focus
  (`down.glsl`, `u_far`), tinted by the look's five colours, with lit edges. `Shot::logo` is nothing where there is none, and then a
  frame is what it was, to the bit.
- The opening is before the song: `Act::opening()` frames, at least 2.7 s, from a little before a beat of the arm (`beats.rs` `swings`
  carries the beat on before the song). The encoder gets the sound with that much silence before it (`encode.rs`, `adelay`), and the
  .look.json says `"music_starts"`. A video without a logo is encoded as before.
- ffmpeg 9.1 brought a new default coder for AAC, `nmr`, and at 384 kbit/s it can loop forever on the first sound after a second or
  more of silence: the first whole song with an opening stood still at the first note. `open_encoder` names `twoloop` now, which is what
  ffmpeg 8 takes by itself (the one in the installer): 175 of 175 starts went through, where `nmr` hung in 9 of 35. A test keeps it so.
- A look with the cover's disc has a circle; one without it says so with `"eye"` (`docs/SCENES.md`, 1b): Gargantua's hole and the
  Spiky ball's pupil.
- Play has the opening too: in the engine's `play` the song's time is below zero in it.
- Clocks: Revolution had none and Cathedral only its sun; Volcano's and the Spiky ball's were hidden for part of the song, Gridrun's
  and Ridgeline's hardly to be seen. All are drawn now, Phoenix Rising's moon is new, and its cover's disc is gone from the bird: the
  owner did not like "the circle in the middle blocking the middle of the bird". Leviathan's calf dives with its mother for some 4 s
  before a drop; that is its story, and it stays.
- Checks: `every_look_shows_how_far_the_song_is` (three tests, 20 s), `the_music_starts_after_the_opening` (a short video: silence, sound
  and length), `an_eye_goes_with_what_it_is_in`, and the ones in `logo.rs`.
- `look -- sheet` draws a look with the settings' logo; `--as film` with the fades and the title of a video, and `--at` below zero
  draws the opening.

## Play: a look live to its song (2026-12-22; not released)

- The owner of this copy, with a picture of the original's newer app: "Is this possible? to do real time previews in app?", then
  "Build it". This is this copy's own version: nothing was read or taken from the original's.
- `docs/UI_PLAN.md` has it: section 3 (`play`), section 4 and section 5 (*Play*). `engine/src/live.rs` draws; `ui/src/live.rs`
  keeps its pictures until the sound gets to them; `ui/src/views/live.rs` is what the window does; `ui/src/player.rs` plays, as in
  the lyric timing editor. It is drawn by the videos' own code (`stage.rs`, and `video.rs` `Curtain` for the fades and the title), so
  the drops, the rings, the lyrics, a story's changes and the climax come when they come in the video.
- It starts at one sample a picture, 640, 960 or 1280 wide by the picture's size in the window, and goes up to four samples where
  the card has time. A card that is too slow gets smaller pictures, then every second, third or fourth one (`SIZES`, `EFFORTS`).
  A song that stands still gets its picture at four samples.
- No look in the app reads its own last frame, which is why it can jump anywhere at once. One that did would be drawn wrong here.
- Measured on an RTX 2060 SUPER in the app: Phoenix Rising, Revolution, Heartwood, Aurora and the story Odyssey at 640 wide, Phoenix
  Rising and the set Lightning Sea at 960 wide, all at 60 pictures a second with none late, also while one look takes over from
  another. It plays 2 to 3 s after Play; the first time a look is ever drawn its shader takes longer (Revolution 14 s). Another look
  takes over in 0.1 to 1.5 s. The gallery's pictures can be made beside it without a stutter.
- For screenshots: `WAVEFORM_PLAY="65"` plays from second 65 as soon as a look shows, `"65 66.5"` also stops at 66.5, and
  `WAVEFORM_SILENT` leaves the sound out. `engine.log` says how long each start took and how evenly it played.
- `cargo test -- --include-ignored` in `ui\` plays with real engines (`a_look_plays_to_its_song`, `a_song_plays_and_changes_its_look`;
  `WAVEFORM_TEST_LOOKS` names other looks), and `tests\api_test.py` asks for `play`.
- Whether sound and picture sit together is the owner's to judge by ear. `SEEN_LATER_S` in `views/live.rs` moves the picture against
  the sound: larger is an earlier picture.

## Phoenix Rising, a new look under Pick (2026-12-22; not released)

- The owner of this copy: "starting with the volcano then having the phoenix rise out of it at a certain climax of the song/beat.
  Like a ball of fire building up at the top then exploding into the phoenix." One look, `phoenix_rising.glsl`: Volcano until the
  climax, a phoenix after it (at first the one of Phoenix; its own since 2026-12-23), and between them a ball of fire that the kicks
  feed. What drives what stands at the top of the file, how it is built in `docs/SCENES.md`, section 1c. Volcano and Phoenix are as they
  were. Role `"pick"` until the owner approves it.
- New in the engine: `engine/src/climax.rs` finds the climax once a song (the last big drop with 12 s or more after it; in a song
  without drops, where it steps up to its strongest) and works out how the ball grows and where the cover hangs. `render.rs` hands
  it to a look that declares `u_rise`, and moves the cover for one with `"climax": true` in its meta; only this one does.
  `still.rs` pictures such a look 5 s after the climax where others are pictured in the first drop, so its tile in the app shows the bird.
- `look -- sheet` takes `--at climax-2,climax+0.5` for such a look.
- `look -- qa` on five songs (three with hard drops, a synthetic break at 174 BPM, a synthetic piano piece without a drop), in Ember,
  Blood Moon and Ice: flash 0.5 a second at most and none over 3, red flash 0.5, dark 0, fog 0, jump 5.7 at most (the burst, in the
  piece without a drop), drop/x 1.78 to 1.97.
- At 1440p with 4 samples on an RTX 2060 SUPER a frame takes 57 ms on the mountain, 64 while the ball grows, 109 in the two seconds of
  the burst and 89 with the bird, where Volcano took 50 and Phoenix 53 beside it.
- Seen at full size and in consecutive frames: the ball's beginning, its growth, the last half second, the burst, the bird's birth, the
  flight and the ending; in all 16 palettes and on five seeds. Whether the climax it picks is the one they would pick, and whether the
  burst sits on the beat, is the owner's to judge by ear.
- Then the owner of this copy gave it a song of their own, sung from its first seconds, with its words, and left the picture to us:
  "you better know what I would like to use for visuals". The words tell this look's story, so the look learned the rest of it, for
  every song. The mountain begins asleep (ash, a breath of light under the stone on each deep beat) and wakes as the song grows: the
  first lava, a sky that reddens, a quiet storm in the smoke, and a view that comes nearer. After the drop the bird climbs through
  clouds after a star. The day comes behind the land in the last 27 s. And a song with two choruses has two climaxes: where the music
  stops the bird folds itself up into a ball of fire, and is born again on the second.
- The engine's side of it: a drop can be marked `"80.01 climax"` (`drops.rs` `Mark`; **Climax** in the app's Drops), `climax.rs` works
  out the waking, the flight and the rebirths (`u_woken`, `u_soar`, `u_again`, `u_next`; `docs/SCENES.md`, section 1c), and
  `video.rs` `Curtain` puts the title of a song that is sung within its first 5 s at its end, where it never showed before.
- `look -- sheet`, `qa` and `bench` take `--drops "80.01 climax,113 soft"` and `--stops` with five colors, for a song whose settings
  are not in this folder.
- That song's lyrics were timed by hand, word by word, against pictures of its sound: speech recognition alone was up to a line off in
  the choruses. An empty timed line in the `.lrc` (`[01:19.20]`) takes the line before it away, which the silence before a drop
  wants. The app's editor cannot make one, so these went into the file by hand, but it no longer loses them when a timing is saved
  (`lyrics::clears`).
- One whole song was rendered with it in High, as they asked: 13,688 frames at 1440p in 21 minutes on an RTX 2060 SUPER, no flash at
  all. A scan of the video found no still or black frame outside its fades; its two largest steps are the two bursts, on the frame of
  the drop both times (80.017 and 168.017 s for 80.01 and 168.02), and nothing else comes to a third of them. They liked it, but for "the
  circle in the middle blocking the middle of the bird" (gone since: the logo's section) and then the bird itself (the section above it).
- `look -- qa` on that song, all of it: flash 0, red 0, dark 0, fog 0, jump 1.0 outside the drops, drop/x 1.58. At 1440p with 4 samples
  a frame takes 70 to 77 ms on the mountain and in the flight, 113 in the burst and 103 to 109 with the bird over the mountain, where
  Volcano took 55 and Phoenix 53 beside it: a fifth more than before it learned all this.
- In the app (a copy of it with two test songs) it stands under Pick and its picture shows the bird. The "drop" button's hover text now
  says "A few seconds into a drop": "Just after the first drop" was not true for this look.
- No set and no story uses it: it already is a story of its own, and a second look on the drops would hide the burst.

## Revolution, a new look under Pick (2026-12-22; not released)

- The owner of this copy asked for "a beautiful new music visualizer style option in waveform that shows off all your capabilities
  and attention to detail", one "that will be shown to the rest of the world", and for one song rendered with it to look at. Role
  `"pick"` until the owner approves it. What drives what stands at the top of `revolution.glsl`, how it is built in
  `docs/SCENES.md`, section 1c.
- New in the engine: `engine/src/record.rs` cuts the whole song into a strip of land once a song and works out the flight, which has
  to know a drop before it comes. `render.rs` hands both (`u_land`, `u_spin`, `u_shot`, `u_lean`) to a look that declares them;
  only Revolution does.
- `look -- qa` on five songs (three with hard drops, a synthetic break at 174 BPM, a synthetic piano piece): flash 2.0 a second at most,
  none over 3, dark 0, fog 0, jump 12.7 at most (the leap on a drop), drop/x 1.45 to 1.60. In Blood Moon, Ember and
  Ice, on one of them: flash 1.0 and red 1.0 at most, drop/x 1.65 to 1.73.
- At 1440p with 4 samples on an RTX 2060 SUPER a frame takes 57 ms from above and 70 ms in the low flight, where Phoenix took 53
  beside it.
- Seen at full size and in consecutive frames: the opening, the low flight, the build, the leap, from above, both ways down and the
  ending.
- One whole song was rendered with it in High, as they asked (10,417 frames at 1440p, 13 minutes on the same card): 1.0 flash a second
  at most, none over 3. A scan of the video found no still or black frame outside its fades, and no jump but the drops and the
  hardest hits of the last one, where the whole record lights up. They have not given their verdict yet.
- In that video the leap starts on the frame of the drop, all three times, 4 to 11 ms after the treble's attack in the sound and 14 to
  56 ms before the bass. Whether it feels right is the owner's to judge by ear.
- Six ready-made sets use it (the owner of this copy: "Add sets"): the record comes on the drop in Gold Record (Saturn before it, in
  gold), Hot Wax (Volcano, in ember), Record Label (Emblem) and Live Wire (Voltage), and the night flight stands before the drop in
  Moving Magnet (Magnetar on it) and Icarus (Eclipse II on it). `look -- qa` on three songs with hard drops: flash 2.0 a second at most,
  none over 3, red 0.5, dark 0, fog 0, drop/x 1.14 to 4.26, jump 15.7 at most (Live Wire). Left out because it got darker on the drop
  (0.66 to 0.91): the night flight before Voltage. No story uses the look yet.

## Cathedral, Leviathan and Volcano, three new looks under Pick (2026-12-22; not released)

- The owner of this copy asked for ideas, was given three, and said "All 3 ideas." Role `"pick"` until the owner approves them.
  `cathedral.glsl`, `leviathan.glsl`, `volcano.glsl`: what drives what stands at the top of each file, how they are built in
  `docs/SCENES.md`, section 1c.
- `look -- qa` on four songs each (two with hard drops, a synthetic break at 174 BPM, a synthetic piano piece): flash 0.5 a second at
  most (Cathedral; the others 0), none over 3, dark 0, fog 0, jump 2.9 at most, drop/x 1.45 to 2.5.
- At 1440p with 4 samples on an RTX 2060 SUPER a frame takes 52 ms (Cathedral), 39 ms (Leviathan) and 54 ms (Volcano), where
  Phoenix took 53 to 54 beside them. The card's clock moves these numbers: in a later run Volcano took 67 and Phoenix 69.
- Seen at full size and in consecutive frames through the build, the drop, the end of a drop, drops close together and soft drops;
  each in all 16 palettes. No whole song has been rendered with them. Whether the tail's beats and the crater's
  flares sit on the kicks is the owner's to judge by ear.
- Six ready-made sets use them (the owner of this copy: "Add sets"): Breaching (Heartwood, then Leviathan), Star Whale (Saturn, then
  Leviathan), Sacred Grove (Heartwood, then Cathedral), Burning Glass (Cathedral, then Phoenix), Seafire (Leviathan, then Volcano) and
  World's End (Volcano, then Gargantua). `look -- qa` on two songs with hard drops: flash 1.0 at most, red flash 2.5 (Burning Glass),
  drop/x 1.27 to 3.46. Left out because the drop came out darker than what is before it: Ocean and Aurora II with Leviathan. No story
  uses them yet.
- Leviathan and Volcano read the seconds since the drop from the engine (`u_drop_age`, `docs/SCENES.md`). Worked out from `u_impact`
  they ran backwards for 0.2 s on a soft drop beside a second look with a `soft_rise`.
- Fixed for every pair (the owner of this copy: "Fix it"): where a soft drop began less than 2 s after another drop, the first look
  showed through by up to a fifth for half a second. `Frames::whole_drops` now keeps the second look until the next drop is all the
  way in. Stories never had this: they take close drops as one.

## Song story: the look changes with the song (2026-12-22; not released)

- The owner of this copy picked it from a list of ideas: "the look changes through the whole song (intro, verse, build, drop,
  ending)". `engine/src/story.rs` finds the parts and says which look is on screen when (`docs/SCENES.md`, section 1a);
  `Look.parts` keeps them in `looks.json`, the sidecar and the `look` event, only when there are any.
- Videos of one or two looks come out as before: 25 frames (three sets, a pair and a look on its own) were the same to the bit.
- The app: the Story mode (`ui/src/views/looks.rs`), seven ready-made stories (`ui/src/sets.json`). A story saved in the app is a
  set with `parts`, in `Saved.sets`; the one being changed is `Saved.story`.
- Seen part by part and through every change on a synthetic hard-hitting song: 2.5 flashes a second at most, none over 3.
- The parts come from the drops and from how loud the song is, not from its words. Whether they fit a song is the owner's to
  judge by ear: `look -- parts` prints them, and moving a drop in the app moves its build and break with it.

## Phoenix, a new look under Pick (2026-12-22; not released)

- The owner of this copy asked for "a bird of fire whose wings beat with the kick. It burns down as the song builds, then is
  reborn on the drop". `phoenix.glsl`; what drives what stands at the top of the file. Role `"pick"` until the owner approves it.
- The wings beat on the engine's own kick list, not on the bass level (that hardly moved them): `stviz/wingbeat.py` and
  `engine/src/wingbeat.rs` (`docs/SCENES.md`), the last thing written in both. Whether the beats sit on the kicks is the owner's to judge by ear.
- `preview qa`'s numbers on a song with hard drops, a synthetic break at 174 BPM and a synthetic piano piece: flash 0, red flash
  2.5 at most (Ember, Bloodmoon), dark 0, fog 0, jump 1.5 at most, drop/x 1.9 to 2.5. 83 ms a frame at 1440p with 4 samples on
  an RTX 2060 SUPER, where Heartwood took 121 and Nebula 119 in the same run.
- Two ready-made sets use it: From the Ashes (after Eclipse II) and Firebird (after Heartwood). 0.5 flashes a second at most.
- In a tool, use one `gl.Engine` at a time: the last one made owns the card's context, and an older one then draws with the
  wrong textures.

## Two looks in one video, and sets (2026-12-22; not released)

- The owner of this copy asked for "combination sets". The engine always could mix a second scene into the drops
  (`drop_scene_chance`, off); now one can be asked for: a job's `drop_look`, `docs/SCENES.md` section 1a. What luck picks is
  as it was. `Look` gained `drop_circle` (its presence says the pair was asked for) and `appearance` (a set's colours over
  the song's own), written to `looks.json`, the sidecar and the `look` event only when there.
- The app: Pick's *On drops* and *Save as set…*, and the Sets mode (`ui/src/sets.rs`, `sets.json`; `views/looks.rs`). Sets
  saved in the app are in its own state (`Saved.sets`), not in `user.json`.
- The first twelve ready-made sets were looked at on two songs and measured on a synthetic hard-hitting one: 2.5 flashes a second at
  most (the two with Voltage), 0 % over 3. Left out because the drop came out darker than what is before it: Ocean with
  Blob, Saturn with Astrolux.
- `parity_projection.py` had failed since Heartwood (its stand-in scene lacked `remembers`); fixed here.

## Heartwood, a new look under Pick (2026-12-21; not released)

- The owner asked for a look of the engine's best, not made for one song. `heartwood.glsl`: a tree of light the song grows
  out of its cover; what drives what stands at the top of the file. Role `"pick"` until the owner approves it.
- It is the first look that remembers a whole song: `stviz/growth.py` and `engine/src/growth.rs` (`docs/SCENES.md`).
- `preview qa` on a song with hard drops, a synthetic break at 174 BPM and a synthetic piano piece: flash 0.5 at most, over 0,
  dark 0, fog 0, jump 1.6 at most, drop/x 1.82 and 2.21. 74 ms a frame at 1440p with 4 samples on an RTX 2060 SUPER
  (Nebula: 107).

## Astrolux's blades, the owner's floor and ceiling (2026-12-21; released in 0.1.0.74)

- The owner, on High drafts of One More Day after 0.1.0.73: the floor they meant was while music plays ("make it
  1.2x", "my main concern was only really the pre drop retractions", "silent should be like 0.01"), then "do 1.4", and
  of the ceiling (0.35 then) "make it 0.45"; on the draft of that, "Release them". `renderCrystalCrown`: `CROWN_FOOT`
  0.01 (a silent band's blade; the Default looks' bars stand 0.012), `CROWN_TOP` 0.45 (a blade at full level, in a drop
  and in a calm part alike), `CROWN_GAIN` (top - foot) / 1.4 = 0.314, `CROWN_DROP` 0.4 of that, `CROWN_CALM` 0.40; a
  build still does not squeeze the blades. The early-out follows `CROWN_TOP` (x 1.08, + 0.06). At 1440p a blade at the
  ceiling reaches about the cover's radius past the ring (195 px; 210 in a drop, the camera nearer). A band reads full
  only at about its loudest 2% (`analyze.py`, the spectrum's reference): about 1% of the blades stand at the ceiling.
- Measured on One More Day as in 0.1.0.73's section (0.1.0.72, 0.1.0.73, now): calm parts 0.123, 0.201, 0.145 tall and
  7.3, 11.2, 13.0 a frame; builds 0.121, 0.213, 0.173 and 9.7, 14.8, 18.4; grooves 0.162, 0.223, 0.180 and 10.5, 12.5,
  15.5; drops 0.246, 0.287, 0.266 and 18.4, 18.4, 23.8; the tallest blades (99.9th percentile) 0.458, 0.505, 0.528.
- `preview qa` (flash, over, dark, fog, jump, drop/x): One More Day 0.0, 0, 0, 0, 1.7, 1.53; Break The Sky 0.0, 0, 0,
  0, 1.9, 1.54; Nova Horizon 0.0, 0, 0, 0, 1.5, 1.49 (jump 0.1 more than in 0.1.0.73 on each). The High draft of One
  More Day measured flash 0.0.

## Astrolux's blades, a higher floor (2026-12-21; released in 0.1.0.73)

- The owner, on a draft of One More Day in Astrolux as 0.1.0.72 made it: "the main circle bars are still not expressive
  enough in quiet parts. they are also too muted in parts before drops. the 'floor' needs to be higher".
  `renderCrystalCrown`: the foot is `CROWN_FOOT` 0.09 (it was 0.05); the gain is `CROWN_GAIN` 0.24 x (1 + `CROWN_CALM`
  0.6 x calm) + `CROWN_DROP` 0.10 x release, calm = (1 - smoothstep(0.15, 0.75, u_energy)) x (1 - release); a build no
  longer squeezes the blades (they were x (1 - 0.48 tension): 0.52 of their height as a drop built). The early-out is
  0.54 (the tallest blade, (0.09 + 1.6 x 0.24) x 1.08, and its glint). Only the blades changed: their sparks (pool B)
  and the rings drawing in before a drop are as they were.
- Measured on One More Day from its analysis, the blades as the shader draws them (the median blade's height on screen,
  then its mean change a frame x 1000): calm parts 0.123 to 0.201 and 7.3 to 11.2; the 20 s before each drop 0.148 to
  0.224 and 9.6 to 13.1; builds 0.121 to 0.213; grooves 0.162 to 0.223; drops 0.246 to 0.287, their motion the same
  (18.4). The tallest calm blade (99.9th percentile) 0.508, a drop's 0.505. Tried and left: a lower exponent on the
  level (taller, but it moved less), twice the gain in calm parts (calm peaks over a drop's, 0.59).
- `preview qa` (flash, over, dark, fog, jump, drop/x): One More Day 0.0, 0, 0, 0, 1.6, 1.52; Break The Sky 0.0, 0, 0,
  0, 1.8, 1.53; Nova Horizon 0.0, 0, 0, 0, 1.4, 1.47. Drafts for the owner (One More Day, Draft quality, seed 0.37):
  before this change and after it. Their answer is the section above.

## Desktop smoothness, Astrolux's blades, Match colors (2026-12-20; released in 0.1.0.72)

- **The desktop.** The owner: "when using WaveForm for a while, the Windows desktop will become less and less
  responsive over time" (another user saw it too), "it seems to affect the desktop window manager". No leak was found
  by measurement: DWM's memory, handles and GPU memory and the session's window count stayed flat over six cycles of the
  picture lane's engine (started, 20 looks drawn, killed as the app's Job kills it), three runs of the app, and six
  engines (GL contexts) made and closed in one process as a batch render does (171 to 175 MB of GPU memory left after
  each close, not growing). The cause found: the engine handed the card each frame in one piece, and a card that
  preempts only between primitives (dxdiag "Graphics Preemption: Primitive", hardware scheduling on) let nothing else
  draw until a piece was done. A probe program (a tiny draw and glFinish, over and over) waited up to 49 ms while
  Gargantua rendered at 4K (p95 48 ms; Voltage 22 ms; 0.2 ms with the card idle). The render at below-normal GPU
  priority alone: median 0.4 ms, p95 still 48. The full-screen triangle cut into 8x8 squares alone: no change. What
  works: every full-screen pass is `gl.STRIPS` (4) bands, and a scene's pass and its particles go to the card in 4
  draws, each followed by glFlush
  (`Engine._pass`): worst wait 5.5 ms (Gargantua), 2.9 (Voltage), 2.4 (Astrolux). 104 frames (26 looks, two moments,
  720p and 1080p) hash the same as with the old `gl.py`; frame times are the same within noise (Gargantua at 4K 57 to 62
  ms before, 58 after). The app also starts every engine process at `BELOW_NORMAL_PRIORITY_CLASS` (`engine.rs`; ffmpeg
  inherits it); the window stays at normal priority.
- **Astrolux's blades** (the owner: the main circle bars are "not expressive enough. It has a hard time capturing the
  beats and vocals. It seems to want to follow the energy/loudness of the song instead. I think it should behave more
  like the circle bars on the default visualizations"). `renderCrystalCrown` reads `crownLevel` (`pow(spec(band),
  1.25)`, as `emblem.glsl`'s bars) where it read `specCurve` (21-point spline of a mip-blurred spectrum), and its height
  is `0.05 + (CROWN_GAIN 0.24 + CROWN_DROP 0.10 x release) x level`, no longer times section energy and loudness. The
  sheen and the tip glint take their attack from `crownWas` (where the band stood 60 and 145 ms ago). Only the blades
  changed: the sparks off their tips (pool B) still read the smoothed level. `preview qa` (flash, over, dark, fog,
  jump, drop/x): Break The Sky 0.0, 0, 0, 0, 1.6, 1.54; Nova Horizon 0.0, 0, 0, 0, 1.2, 1.49.
- **Match colors** (the owner: "on some of the visualizations, it doesn't alter the colors of the badge to match the
  themes like the "default" ones do. Can you make that a toggle option (default on)?", then "default off for cover
  art"). Settings, Logo and cover, one row: **Logo** (`[look] badge_recolor`, true) and **Cover** (`cover_recolor`,
  false). `cover.dress`: `the_badge` lays any badge into the look's colours in every look (the cover's hues, a named
  palette's, the song's own; WaveForm's "emblem" colours keep it as drawn); off, its own colours everywhere, the Default
  looks too. `the_cover` gives the cover in the middle and what a world shows of it (`u_art`) `tint()`: a quarter of
  the way to the look's colours when they are the cover's own, three quarters otherwise; its chroma is the blend of the
  two, so a hue across the wheel does not go grey (`_toward(vivid=True)`; the backdrop's arithmetic is unchanged, checked
  to the bit). `preview.pictures` gives a world its colours now; the app's still key has both settings. Tests:
  acceptance 5b, `api_test` (settings), `cargo test` (`match_colors_is_on_for_the_logo_and_off_for_the_cover`; the
  slider test runs in a 1000-point-high window: the camera slider is just under the fold of an 800-point one).

## Astrolux, another agent's look (2026-12-20; role `pick`; the owner: "added a new visual, release it", released in 0.1.0.71)

- `shaders/scenes/astrolux.glsl` (its comments say what each part does): three armillary rings round the cover over a
  mirror pool, crystal blades to the spectrum, braided ribbons carrying the notes (`clock_age`), the waveform on the
  outer ring, a shockwave and a globe lattice on drops, a jewel once round per song. 733,184 particles. The cover is in
  the disc (not a badge look) and behind (`cover_stage`, so Size and Brightness apply). Released as it came: nothing in
  it was changed here.
- Checked before it was committed: stills (calm, groove, drop, the channel's palette), acceptance, API; `preview qa`
  (flash, over, dark, fog, jump, drop/x): Break The Sky 0.0, 0, 0, 0, 2.1, 1.56; Nova Horizon 0.0, 0, 0, 0, 1.0, 1.50.

## Gargantua and Eclipse II (2026-12-19; role `pick`; the owner: "push new look updates", released in 0.1.0.70)

- **Gargantua**, `shaders/scenes/periapsis.glsl` (its comments say what each part does), Codex's black hole, finished by
  another session. The owner: "rename it to Gargantua". Only its name changed: the id stays `periapsis`, which sidecars
  name, as Glasswing's stays `default_v4` (`looks.ALIAS` takes "gargantua"). What the owner asked of it holds for any
  later change: cinematic and slow, so nothing changes size with the music (the camera follows the look's clock alone);
  no spray in front of the disk; the disk reaches both sides of the frame; detail is added, never taken away; the hole
  stays the darkest part of the frame at a drop; the waveform's hairline inside the ring, its wave a quarter lower than
  in the second version; a quarter more shine in drops and loud passages.
- **Eclipse II**, `shaders/scenes/eclipse_ii.glsl`. The owner: it "needs to have the "moon" replaced with the badge/cover
  art". It is a badge look now (`"disc_art": "emblem"`, `"disc_meter": true`): the badge in the disc, the cover behind
  (`cover.backdrop`), or the cover in the disc for a song that picks it. The badge moves with the kicks as in the other
  badge looks (`pulse` was 0). `placed()` scales the figure when lyrics make room. The bead burns over the badge's edge
  through the disc's visibility, as the first Eclipse's does.
- `shaders/post/composite.glsl`: the disc's picture is cut at its own edge. A disc drawn smaller (lyrics) reads the
  mipmaps, whose border is not clear, and left grey marks at its top, bottom and sides; they were in every badge look.
  Measured on 12 looks: only those patches change, up to 22 of 255 with lyrics, 5 at rest.
- Rejected by the owner on 2026-12-19: Periapsis II (a second version) and Chrysalis (a flight through a nebula). Their
  files and notes are in `previews\rejected scenes\` (git-ignored); the long notes on Gargantua's making are in
  `previews\wip\periapsis\NOTES.md` (git-ignored).
- Checked here before they were committed: stills (calm, groove, drop), all 16 palettes, acceptance ALL PASSED, API OK;
  `preview qa` (flash, over, dark, fog, jump, drop/x) on two songs each, at worst: Gargantua 0.5, 0, 0, 0, 3.2, 1.53;
  Eclipse II 0.0, 0, 0, 0, 2.4, 1.66.

## Aurora II, another agent's look (2026-12-17; role `pick`; the owner: "lets include the new aurora style and release", released in 0.1.0.68)

- `shaders/scenes/aurora_ii.glsl` (its comments say what each part does): a world (`"cover": "world"`, no disc,
  `"rings": ["none"]`), the northern lights over a mountain lake at night, a cabin with a lamp and a landing on a wooded
  island, the sky mirrored in the lake. Two curtains: a sheet folded back on itself (`sheet`, its spans solved at the
  turns) and a current wound round a moving eddy (`vortex`). Each ray owns a pitch: its foot shows the attack, higher up
  the sound that left the foot earlier (`RISE_TIME`, read from the full-rate spectrum rows with `shutterOffset`). The
  curtains sink through a build and the impact (`gather`) and rise over the drop (`openSky`); a drop adds a second
  sheet, and the newest drop's row of `u_hits` (`"ring_hold": 4.8`) sends a white wave through the curtains and a swell
  across the lake from the far end of the valley. Kicks light the foot (`drum`), bass travels out across the lake,
  treble attacks launch meteors, a crescent crosses the sky once per song (`moonPosition`). The cover is a faint glow in
  the sky (`art_soft`, `art_cap`, `u_cover_fit`), so Size and Brightness apply.
- Its colors are the song's (0.1.0.69; the owner: "it seems that the aurora II doesn't follow theme colors"): `light()`
  takes `tint(C_MID)` for the base of the curtains (`green`), `tint(C_HI)` for the lip and the air (`blue`),
  `tint(C_HOT)` high up (`red`), and the kick and drop light (`ice`) from those two toward white. The names are the
  Aurora palette's colors, which give the look as first made. In 0.1.0.68 they were fixed and the palette only tinted
  them, so all 16 palettes gave the same green, blue and violet.
- The original `aurora` (a world, role `main`) is unchanged.
- Checked here before it was committed: `check_scenes` clean, stills (calm, groove, drop), `preview qa` on the hardest
  song flash 0.0, over 0, dark 0, fog 0, jump 4.1, drop/x 1.38; acceptance ALL PASSED, API OK. Its study files are in
  `previews\wip\aurora_study\` (git-ignored).

## Mandala II, another agent's look (2026-12-16; role `pick`; the owner: "just updated Mandala", released in 0.1.0.65)

- `shaders/scenes/mandala_ii.glsl` (its header says what each part does): a badge look (`"disc_art": "emblem"`), a
  flower of pleated silk and enamel in three whorls; each petal owns a pitch, its fold opens to that note and the light
  in its veins remembers the attack. Lace in a tilted plane behind the corolla (fourteen loops) carries each note out,
  reaching a loop's far end about a second after the attack. The folds hold closed through a build and the impact
  (`fold`), then open over the drop (`bloom`); a main drop lets a flower of sparks loose, soft drops do not. In the
  second half of a song the folds turn over the other way. Point pass: `"particles": 670720` (AIR + 65536 points
  with fixed identities). The cover behind goes through `art_soft` and `art_cap`, so Size and Brightness apply.
- The original `mandala` (a world, role `main` and `drop`) is unchanged.
- Draft: `D:\Shared\Subharmonic Horizon (Mandala II).mp4` (High, the equalizer playing, seed 0.2601; flash 0.0).
  Checked here before it was committed: `check_scenes` clean, stills at 20 s, the drop and 130 s, `preview qa`
  Velvet Eclipse flash 0.0, over 0, dark 0, fog 0, jump 1.1; acceptance ALL PASSED, API OK. Its study files are in
  `previews\wip\mandala_study\` (git-ignored).

## Magnetar, Codex's look (2026-12-15, made beside Tension and Voltage; role `pick`; the owner: done)

- `shaders/scenes/magnetar.glsl`: the badge inside a twisted magnetic field. 768 flux lines on six sheets carry
  luminous dust; a note enters a line at its root and travels along it. Round the rim, 180 filaments (one per pitch)
  rise with the spectrum and spray sparks on new notes. A build draws the field in and a drop opens it out; a main drop
  sends a shell of sparks out at its real age (`u_hits`). A light circles the bezel once a song (`progress()`), the
  badge's equalizer plays (`meter`), and `"clock": [0.18, 0.32, 0.87]` slows the field in quiet passages.
- The engine's point pass it brought (`stviz/gl.py`, `docs/SCENES.md` section 1c): a scene with `"particles": N`
  (up to 2,000,000) also has a vertex stage, `particle(id, ...)`, compiled from the same file under `WF_VERTEX`.
  After the full-screen triangle, each sub-sample draws N points: Gaussian splats added before bloom, no depth buffer,
  radius capped at 14 px. Magnetar draws 880,768. `tests\acceptance.py` "5h particles" checks that the points leave
  the badge and its visibility alone, change with the seed and leave no trail across a seek.
- Its drafts were on Hold My Ground. Committed on the owner's word that it is done (2026-12-15).


## Voltage (2026-12-15; I to IV by Opus 5.5, V and the start of VI by Codex, VI finished by Fable 5.2; role `pick`; VI done, released in 0.1.0.62)

The owner on VI: "voltage is done. Almost, make cover art 15% more visible make a release". `cover_back` returns 1.15
times its light; measured in frames (three cached covers, three moments, outside the badge): the cover adds 18 % more
light on average, 16 to 22 % by moment.
Then (2026-12-16): "tune down the background bolts to be 20% less bright and fire 20% less often", and the "tiny edge
fringes" (the cage, `cage()`) "barely noticeable, but still there". `_sky` skips every fifth hit that would light the
sky (never a drop's) and gives every bolt 0.8 of its strength: on the synthetic song 2332 bolts became 1980 (the hits
left let more of their extra bolts through), the strongest 0.98 became 0.79. The cage's sparks have `FRINGE_REACH` 0.55
of their length and `FRINGE_LIGHT` 0.25 of their light.

**Voltage VI.** The owner on V: "Plasma arcs look better, but feel like they aren't realistic enough, like too much like a
kids plasma ball rather than a high voltage tesla coil complete arc", "more detail, better electricity physics/detail",
"the transitions from plasma back to normal", "more sensitive to the beats, grooves, vocals, drops, and music, and less
repetitive in the 'normal' static", "more background bolts too that scales with volume, as in low volume+kicks vs high
volume + kicks and everything in-between", "needs to feel more impactful", "we dont' need to be limited to 3 arcs also,
scale with music's energy", "Use your own intuition". Then: "no release, just want to see a finished voltage".

Codex was cut off by its usage limit with a first VI that compiled and passed `qa`. In consecutive frames at 1:1 its arcs
were still smooth, thick tubes that hardly moved, its voice sparks and branches were drawn four times side by side (they
moved between sub-samples), and the drop's white flash turned the dark grey. What is there now:

- **`stviz/voltage.py`** works the electricity out a song ahead (`timeline`, 1.5 s a song, once): a table of vec4s a frame,
  `u_discharge[43]`: the mix; the last kick and snare; 12 arcs (`_arcs`: when each strikes, how long the music feeds it,
  when it lets go and cools, where it lands; on a hit one arc leads, and successive hits strike opposite sides); 10 bolts in the sky
  (`_sky`: how many, how bright and how long by the volume the hit lands in); 5 notes (`_notes`: tonal peaks tracked from
  onset to release, spread over the rim by the song's own range, one leading). All of it on the analysis' 60 Hz ticks, so a
  Draft and a High strike alike and a seek can land inside a strike. `gl.py` hands it to a scene that declares it.
- **The arcs** (`voltage.glsl`, its header says it all): the coil fires 30 strokes a second, each a thin core that finds its
  own way round the channel's small bends (`route`: midpoint displacement with sharp, rare kinks; the smaller a bend the
  sooner it is thrown again), the four before it still glowing over it. `braid`: a second way for a moment. `tree`: the
  first stroke lights every branch it tried. Letting go: what is left at the badge falls shorter with each stroke (`reachOf`)
  while the gas along the way parts into beads, rises and goes out (`embers`). Standing arcs swell with the lead (`sing`).
- **Who does what**: kick: strikes from the badge, violet because they did not get across (`strikeOf`), and new arcs. Snare:
  the cage's wires spit inward (`cage`). Hats: sparks creep along the rim (`creep`). Notes and voice: a spark each. Build:
  the corona stands up and the cage crackles all round, then it draws in. Static gathers on one side and wanders.
- **Engine**: `post.flash` (default 1) scales the drop's white flash; Voltage has 0.30, its strikes are the flash.
- **Measured** (`previews\voltage_vi\respond.py`, `respond_show.py`: the light outside the badge at each event against the
  0.1 s before it, V's video against VI): kicks in loud parts 1.19 to 1.91 times, in quiet ones 2.08 to 3.38, snares 1.09 to
  1.51, notes outside drops 1.10 to 1.22, in drops 0.99 to 1.08; following the volume within a phrase 0.26 to 0.48. Bolts in
  the sky a kick: 1.2 under volume 0.4 up to 3.8 over 0.9, seven times the light. The owner has not judged any of it by ear.
- Checks: `qa` One More Day flash 1.0, jump 13.8; Break The Sky 1.5, 14.4; Sea of Glass 1.5, 16.6 (one kick at full size out
  of a hold, 70.80 s; looked at: a strike, no strobe); over, dark and fog 0 on all three. 18.9 ms a frame at 1440p with 4
  samples. 783 stress frames (12 seeds, 60 and 30 fps, palettes, badges, lyrics layout), odd sounds at three rates;
  `tests\acceptance.py` ALL PASSED with a new "5j voltage".
- A change to `stviz/voltage.py` alone does not redraw the app's stills (their key has the shader's time): touch the shader.
- Scripts and stills (git-ignored): `previews\voltage_vi\` (`strip.py`: consecutive frames with what drives them, also
  cropped at 1:1; `see.py`, `validation.py`, `edge_cases.py`, `sky_check.py`, `notes_view.py`; the steps as `voltage_vi_*.glsl`,
  Codex's as `voltage_vi_b.*`, V as `voltage_v.glsl`).
- Draft of VI: "Voltage VI" (One More Day, High, the equalizer playing, seed 0.37) in `D:\Shared`, next to V: flash 1.5 at
  most, all four drops on their own frame, the sound where the song has it (0 ms at five places). 6 min 40 s to render.

**Voltage V** (Codex): the badge got its wound metal rim and the tiny spark that makes one lap in its track; the distant
lightning crosses the frame; three long arcs (bass, mids, treble) slid over the cage, whose mesh shows only where an arc
lands; the light leans toward the selected colours ("dont forget that color should lean towards the color theme chosen").
The rim, the tracker, the mesh and the colours are still V's. Earlier rounds are described below.

The owner on Tension's draft: "progress tracker is too visible. try a different style", "rainbow effects are a little
much", "the style seems pretty minimal, just a 'simple' ring", "rejected. try something else. this should be a
visual/audio cinematic experience". High draft of One More Day again.

- `shaders/scenes/voltage.glsl` (the header says it all): the badge is charged and the music is its discharge. The
  StaticTrapeze badge already has lightning printed round its rim; this carries that charge out into the frame.
  - Calm: a few long plasma filaments, as in a plasma lamp, wander out from the rim on the musical clock. Each stands
    in its band's direction (bass at the top, mirrored) and reaches as far as the band is loud, so the tips draw the
    spectrum's outline; kicks light them and throw them a little further. Louder passages bring more filaments, quicker,
    with branches (20 at most, the seed sets where they stand and how they wander).
  - Build: the filaments are drawn back into the rim, a white corona gathers there and crackles (short jagged sparks
    re-drawn 14 times a second, small enough not to count as flashes).
  - Drop: lightning to the frame's edges, seven jagged branching channels (one or two great ones), a new set per drop
    (seeded by the drop's start; meta `ring_hold` 60 keeps the drop's row so long drops keep their set). Cores flicker
    on every kick, the wide glow holds (a wide light that flickers is a strobe). Sparks thrown off on the kicks fall as
    they cool; one soft swell of light, the drop's shock, runs out through the air. The plasma steps back in a drop.
  - The air: a dark haze lit where the discharge is, the storm flickering far off in it now and then (dim, slow, more
    often when the music is loud), the cover dim and soft behind it all.
  - Clock: a small ball of lightning drifting once round from the top at 0.93 of the frame's half height: a few
    pixels, dimmer than the filaments (the owner found Tension's ball and its knot of rings too visible).
  - Colours from the cover, cores white-hot: blue covers give blue lightning, gold ones gold; no spectral colours.
- What came first and did not work (stills only, nothing rendered): "Radiance", the badge as a light in a cloud of
  black glass debris in haze, with volumetric shafts, a blast on the drop and the debris falling back. Per-shard
  shadows made a starburst of planks, broad shadows from drifts made muddy brown haze, and the debris read as
  confetti. Its last state is in `previews\radiance_dev\` (git-ignored).
- Checks: `qa` One More Day: flash 0.5, over, dark and fog 0, jump 9.7, drop/x 2.54; Break The Sky: flash 1.0, jump
  3.4, drop/x 1.50. 17.8 ms a frame at 1440p with 4 samples (Cymatics 15.5). `check_scenes()` []. Stills on the covers
  of Deep Territory, Velvet Eclipse, Above the Clouds, Gold to Silver, Break The Sky, Sea of Glass.
- Draft 1: One More Day, High (1440p60, 4 samples), the channel badge with its equalizer playing, seed 0.37. The
  owner: "Looks nothing like electricity at all. i like the idea, but model it after electricity/lightning/tesla coil.
  Attention to detail matters here with how it behaves with the waveform data", "model it after ACTUAL
  electricity/lightning/tesla coil".
- Round 2 (the round-1 list above is what it replaced; the shader's header has round 2): the badge is the top load of a
  singing Tesla coil. What made round 1 read as roots and fire rather than electricity, and what replaced it:
  - Shape: smooth wavy filaments and orange glow. Now every spark is straight pieces with kinks at every scale, the
    angle about the same at each (`kinks`: piecewise-linear noise, amplitude times frequency constant per octave), the
    tortuosity real sparks and lightning have; it forks, each branch leaving at an angle and bending back to follow
    the field, carrying a share of the current, thinning to every tip. White-hot cores, the blue-violet glow of air
    breaking down (physical colours: the cover's are in the backdrop, not in the sparks).
  - Time: filaments that persisted and wiggled. Now a new set of sparks every frame (a coil fires again and again; a
    camera catches one set a frame), so it crackles as footage of a real coil does; only the corona and the air's
    glow are smooth.
  - The music: a spark stands in its band's direction (bass at the top) and is as long as the square root of the
    band's power (a Tesla coil's spark length goes so with power); longer sparks carry more current; highs bring more
    sparks; each frame's sparks are as strong as the waveform in the frame's 43 ms against the moments round it
    (`u_wave`); quiet notes still throw small sparks (the owner on Cymatics' outro: "too still even though there were
    quiet sounds still playing"); silence leaves the corona.
  - Kicks fire a bolt where the music is loudest; in a drop, lightning to the frame's edges, the same channel through
    its return stroke and the strokes after it. The kick's moment comes from `u_kick` itself (age = -0.18 ln u_kick
    for a full kick: constant while it dies away, so the channel holds and a new kick gets a new one). The re-strike
    flicker is in the thin core only; the glow follows `u_kick` smoothly (with the flicker in the glow `qa` gave 3.5
    flashes a second). Five bolts at the drop's first kick. Streamers shrink while a bolt carries the charge.
  - Gone: the plasma tendrils, the drop's shock ring, the sparks thrown off, the far storm flickers, `ring_hold`.
- Checks (round 2): `qa` One More Day: flash 2.0, over, dark and fog 0, jump 12.9, drop/x 1.60; Break The Sky: flash
  2.0, jump 5.9, drop/x 1.51. 14.6 ms a frame at 1440p with 4 samples. Stills on the six covers above: white-violet
  discharge on each, the cover's colours behind it.
- Drafts of round 2: "Voltage II" (One More Day, High, the equalizer playing, seed 0.37), then "Voltage III", the
  same with quiet notes throwing visible sparks (II's first 35 seconds were nearly empty).
- The owner on III: "electricity speed can be lowered slightly", "Kicks should probably have quick 'big' arcs", "on
  average it should be pretty small arcs since beats and kicks and drops have all the 'energy' for this style, but the
  floor/calm parts can be the near same as current", "by nature electricity is 'peaky'", "when an arc is long enough,
  long enough to touch the edges of the screen, it should be more 'plasma like' and slow, like how a real tesla coil
  behaves with a faraday cage", "strikes and plasma arcs should have realistic lighting that affects the badge too, as
  that lighting should be the 'light' source in this style", "we are almost there!"; then "should be more color
  matching. just slightly", "the tracker should be a little 'sparky' around the badge border, not out in the
  background", "the slow dissipating bolts are good, but only for background purposes, not the 'main' arcs and
  bolts". Asked, they chose: a spark lives 1-2 frames, keeps its path and grows outward; a kick's arc goes half to
  three quarters of the way to the edge by how hard it hits, gone in about 0.2 s; arcs reach the edge and turn to
  plasma whenever the music is loud enough (not only in drops); the badge dimmed and lit by the arcs, its equalizer
  still glowing on its own.
- Round 3 (the shader's header has it):
  - Streamers: each of the 14 lives one or two frames (62 % a pair: 72 % of its length, then all of it on the same
    path; its second frame reads the spectrum a frame back, so the shape holds), about 0.7 new sparks a slot a frame
    instead of 1. As long as 0.38-0.44 times the square root of its band's power whatever the volume, plus up to 0.48
    the moment its band rises (`riseAt`: the band now against 0.09 s before): small on average, peaky. Shorter while a
    kick's arc or plasma carries the charge.
  - Kicks: one arc (two in a big moment: `u_big` over 0.4, or a drop) toward where the music was loudest as the kick
    hit, 0.5 + 0.25 x hardness of the way from the rim to the frame's edge (`toEdge`); hardness is the low end's rise
    at the kick's moment, with `u_big`. Gone by 0.24 s of the kick's age as `u_kick` gives it (-0.18 ln u_kick, as in
    round 2): a weaker kick reads as older, so its arc is dimmer and shorter-lived. A calm part's at a quarter
    (`kickW`). Four arcs on a drop's first hit (`u_impact`), gone in 0.3 s.
  - Plasma: `Pz` = smoothstep(0.58, 0.86, max(u_energy, 0.92 u_drop)). Up to three arcs (Pz past 0, 0.40, 0.75), each
    from its own third of the rim to a point on the frame's edge. Short of it, a long streamer reaching (a new one
    every two frames); connected, `plasmaArc`: the strike's jagged path kept, writhing slowly (three drifting waves
    pinned at both ends), bowed upward by its heat, hot knots drifting along it, a thick core and a wide sheath, a hot
    spot where it roots and a splash of short sparks where it lands. A new path when `u_kick_acc` x 0.05 passes a
    whole number: every several seconds of drumming, on a hit (x 0.7 re-routed on nearly every hit of a drop).
  - Far off: a kick sometimes (20-70 % by `u_big`) lights a soft-cored bolt far behind, which fades with `u_kick`
    as round 2's bolts did. The main arcs are the quick ones.
  - Light: `lineLight`, the light of a straight source on a surface h behind it (1 under a long source, (h/d)^2 far
    off, cos-weighted). Every spark, arc and plasma channel is a source. The backdrop (h 0.22, the far bolts 0.10)
    is the cover times 0.30 + 1.3 E, and the air glows with E. The badge (h 0.10) gets the light map's gain 0.50 +
    1.2 E / (1 + 0.45 E): dimmed where nothing fires, its rim brightest where a spark roots; with the equalizer,
    `meter(q, 1)`'s print gain is multiplied by it and its LEDs are left alone.
  - The glows read a spark's sideways offset rather than the slope-corrected distance: that one steps at every kink
    and drew combs in the plasma's wide glow.
  - Colours: the physical white-violet with a little of the cover's palette (cores 10 %, glows 28 %, halo 32 %, the
    light on the backdrop 35 %).
  - Clock: a hot spot just outside the rim crawling once round from the top, four small sparks hugging the rim off it,
    new every two frames. The ball of lightning out in the frame is gone.
- Checks (round 3): `qa` One More Day: flash 1.0, over, dark and fog 0, jump 8.1, drop/x 2.74; Break The Sky: flash
  1.5, jump 8.1, drop/x 2.14. 12.3 ms a frame at 1440p with 4 samples (round 2: 12.6). `check_scenes()` [],
  `tests\acceptance.py` passed. Stills on the six covers above: the arcs light each backdrop in its own colours.
- Draft of round 3: "Voltage IV" (One More Day, High, the equalizer playing, seed 0.37).
- Stills and scripts (git-ignored): `previews\voltage_dev\` (`see.py`, `covers.py`, `high.py`; round 1 as
  `voltage_round1.glsl`, its steps as `voltage_v*.glsl`, round 2 as `voltage_round2.glsl` and its steps as
  `voltage_r2*.glsl`, round 3 as `voltage_round3.glsl`).

## Tension, Opus 5.5's look (2026-12-15, the day's third answer): rejected, removed

Rejected on its first draft (the owner's words are in the Voltage section above). The scene was removed; it is in git
history (09e322d) and `previews\rejected scenes\`. What follows is how it was made.

The owner asked once more for "a beautiful new music visualizer style option ... that shows off all your capabilities
and attention to detail", "general, not track specific", "something we could have never imagined could have been
made", with a High draft of One More Day. A channel look (`"disc_art": "emblem"`), abstract light round the badge like
the two accepted ones, but a phenomenon neither uses: photoelasticity, the colours stressed glass shows between
polarising filters.

- `shaders/scenes/tension.glsl` (the header says it all): the badge is fitted into clear crystal between two polarisers
  on a light box; unstressed crystal is dark, stress turns the light's polarisation and comes through in the
  interference colours of the Michel-Levy chart. Every pixel's retardation is summed over 16 wavelengths through CIE
  colour matching (table made with Wyman's fit), with the lamp's spectrum (white narrowed toward the cover's colours) and
  the crystal's dispersion; rings finer than a pixel are averaged analytically (their cosine term attenuated by the
  retardation's change across the pixel, `fwidth`).
  - Equalizer: a hoop of crystal (a round glass rod) round the badge, bent into the spectrum's outline (15-band
    B-spline, bass at the top, a sixth of a second of history so it heaves and does not twitch). Its stress is beam
    bending, `sigma = E (k - k0) y` from the outline's curvature, plus stretch: stripes along it about a dark line,
    bright where it bends hard, grey glass at rest; a loud passage stretches it into the second order's blues and
    greens. Retardation follows the rod's thickness (colour fades at its outline); it refracts the backdrop and has a
    glint.
  - It rings like a bell: its bending modes n = 2, 3, 4 driven by the bass attacks of the last two seconds (each mode
    the convolution of `thump(age)` with its own decaying sine) and struck hardest by the drop's row.
  - Bezel: a narrow band of fine rings at the rim (exp profile, crisp edge just past the first order so no white glow),
    and Flamant rosettes at 20 pins (compact, so their low-order tails do not haze).
  - Thump: the badge's swell presses harder (new rings at the rim, the hoop stretched). Build: the fit tightens, the
    hoop draws in. Drop: one thin stress wave (a Gaussian packet of about three orders) leaves the badge and runs off
    the frame (meta `ring_hold` 3.5). Polarisers turn slowly: faint isoclinic brushes. Clock: a steel ball at 0.93 of
    the dial with its own knot of rings. The seed sets the rod's gauge and gap.
- What did not work, so it is not tried again: filled stress fields round the badge (Flamant 1/r, Lame, Kirsch) wash
  the frame in first-order white or read as tie-dye bands; many orders average to a cream fill; per-pin rosettes alone
  are a crown of "eyes"; a stress ring per attack is a target of rings (and Cymatics' device). Thin lines on black are
  what look good: the hoop and the one drop wave.
- Checks: `qa` One More Day: flash 1.0, over, dark and fog 0, jump 1.4, drop/x 1.27; Break The Sky: flash 1.0, jump 1.3,
  drop/x 1.24. 19.5 ms a frame at 1440p with 4 samples (Cymatics 17.5). `check_scenes()` []. Stills on the covers of
  Deep Territory, Velvet Eclipse, Above the Clouds, Gold to Silver, Break The Sky, Sea of Glass.
- Draft 1: One More Day, High (1440p60, 4 samples), the channel badge with its equalizer playing, seed 0.37.
- Stills and scripts (git-ignored): `previews\tension_dev\` (`see.py`, `covers.py`, `high.py`, the earlier versions as
  `tension_v*.glsl`).

## Cymatics, Opus 5.5's look (2026-12-15, the day's second answer; accepted, released in 0.1.0.61; role `pick` since)

The owner asked again for "a beautiful new music visualizer style option ... that shows off all your capabilities
and attention to detail", "something we could have never imagined could have been made", with a Standard draft of
Deep Territory. Every look rejected so far depicted a thing, creature or place (Fountain, Dandelion, Sanctum, Pelagia
and the rest); the one accepted, Glasswing, is light round the badge. So this is a channel look (`"disc_art":
"emblem"`) and nothing in it is a picture of anything: it is light.

- `shaders/scenes/cymatics.glsl`: the badge stands in a shallow pool of clear liquid with the cover on its floor; the
  music drives the badge, the badge drives the liquid, and the liquid gathers the lamp's light into caustics on the
  floor. Everything that moves is one surface's slope field (`slopes()`); its Jacobian (finite differences, a pixel
  either way) gives the light, 1 / |det J|, three times with a slightly stronger bend for a fringe each (dispersion,
  in the look's colours). Caustics only move light about, so the frame's average hardly changes: no flashes.
  - Equalizer: a mound round the badge, each direction as high as its band (15 bands joined by a B-spline, Default
    v3's way, bass at the top); its fold is a bright line as far out as the band is loud.
  - Rings: each direction carries its band out from the moment it left (`clock_age`); the bass sends long rings, the
    mids short ones. Soft: no bright ring on every kick outside a drop (the owner's ring rule).
  - Figure: standing N-fold waves (Faraday waves), N = 5..8 from the seed. The second half of the song has N + 2
    (wrapped into 5..8), faded over between 0.55 and 0.65 of the song, so a later drop draws a figure of its own
    (Deep Territory at seed 0.37: 6-fold, then 8-fold).
  - Drop: the drop's ring (`hit_rings`) is one great ring of liquid; the figure crystallises behind it.
  - Clock: a floating drop at 0.93 of the dial, once round from the top; its lens gives a bright point and a ring of
    shadow, and it draws a Kelvin wake (two arms at 19.5 degrees).
  - The cover keeps its own colours under the lamp (only the gathered light carries the look's); a pale cover is
    held lower, or the pool turns to haze.
  - Its own clock (`[0.12, 0.30, 0.80]`): caustics amplify every change in the waves, and at the musical clock's pace
    a drop's lattice boiled. At 0.8 of real time it evolves.
- Checks: `qa` Deep Territory: flash 1.0, over, dark and fog 0, jump 1.0, drop/x 1.33; Break The Sky: flash 1.0,
  jump 1.7, drop/x 1.32; Above the Clouds: flash 1.0, drop/x 1.24. 16.5 ms a frame at 1440p with 4 samples.
  `check_scenes()` []; `tests\acceptance.py` ALL PASSED. Stills at seeds 0.1, 0.37, 0.6 and 0.9 (5- to 8-fold) and on
  the covers of Gold to Silver, Above the Clouds and Velvet Eclipse.
- Not in the terminal runner's menu (it prints the four Defaults by hand); `--look cymatics` and the app find it.
- Draft 1: Deep Territory, Standard, the channel badge, seed 0.37. The owner: "I like the water idea. lean into it.
  make ripples and reflections MUCH more accurate and polished. then do a high quality draft with the badge equalizer
  too".
- Round 2, the water made real (the shader's header says it all):
  - The surface is one height field whose waves obey water's dispersion, w^2 = g k + (tension / density) k^3, on the
    look's clock: six wavelengths (0.40 down to 0.052), each driven by its band, each carrying the sound it set out
    with at its own group speed (`clock_age`), its crests at their own phase speed, the short ones damped by viscosity
    (2 nu k^2), steep crests sharpened (second-order Stokes). A kick's packet spreads into rings within rings.
  - The drop's ring is a ring train from the drop's row in `u_hits`: every wavelength's group leaves the badge at
    once, so it spreads as a stone's rings do in a pond.
  - Reflections, by Fresnel's law for water: a ring lamp low over the water is mirrored as a ring round the badge,
    nearly perfect in a calm passage and bent and broken by the waves, its diffuser a soft sheen; a small lamp high
    overhead glints on the ripples' flanks (not on the dimple's wall, where it made blots by the badge). Fine
    capillary ripples driven by the treble shimmer the reflections only: a mirror image is far more sensitive to
    them than the light on the floor. Four plane waves in the caustics made a honeycomb mesh over the frame.
  - Refraction and caustics use the same slope with the pool's own constants (1.5 deep, n 1.333: 0.375 a slope);
    the light focuses under the crests, so the equalizer is a dimple (the water drawn down round the badge).
  - The cost went down: what the sound drives is read once a pixel (`Sea`), only the waves are evaluated five times.
    11 ms a frame at 1440p with 4 samples.
  - Checks: `qa` Deep Territory: flash 1.0, over, dark and fog 0, jump 2.4, drop/x 1.47; Break The Sky: flash 1.0,
    jump 3.7, drop/x 1.35; covers of Gold to Silver, Above the Clouds, Velvet Eclipse; acceptance ALL PASSED.
- Draft 2: Deep Territory, High (1440p60, 4 samples), the channel badge with its equalizer playing (the song's own
  colours' "equalizer"), seed 0.37. The owner: "ripples should continue until they are off screen especially during
  drops... do another attention to detail pass please".
- Round 3:
  - Why they stopped: the engine handed the drop's row over only while its ring lives (2.25 s), so the slow groups of
    the train vanished mid-screen; a kick's ring keeps its own sound only while it is younger than the spectrum's 4.27
    s, and at the old speeds a groove's rings got about 0.9 out before they blurred into the long average; and the
    lamp lit the edges a third as much as the middle.
  - Engine: scene meta `ring_hold` (seconds, `gl.hits_at(..., hold)`, `Engine.ring_hold`, set by `pipeline` and
    `preview.dress`): the newest main drop's row stays that long, after the others. Every other look leaves it at 0
    and gets exactly what it did (acceptance checks the row's going, its keeping and that nothing is added while the
    ring lives). Cymatics: 6.5 s, its train runs until it has left the frame.
  - The water 1.5 times as fast (G and S times 2.25, viscosity with them) and its clock `[0.15, 0.32, 0.85]`: a ring
    crosses the frame within the sound the engine remembers in a drop (to the corners) and gets 1.2 out in a groove.
    The lamp lights the pool out to its edges (half as bright there as in the middle, was a third).
  - Detail pass at full size: the overhead lamp's glints fade beyond 0.95 (far out only the steepest ripples could
    give one: specks), are softer and dimmer; the treble's shimmer on the reflections is half what it was (it bent
    the mirrored ring into a zigzag like lightning); the train's two shortest wavelengths are weaker (a hard thin arc
    at its front).
  - Checks: `qa` Deep Territory: flash 1.0, over, dark and fog 0, jump 3.4, drop/x 1.46; Break The Sky: flash 1.0,
    jump 3.8, drop/x 1.34. Acceptance ALL PASSED, API OK.
- Draft 3: Deep Territory, High, the equalizer playing, seed 0.37. The owner: "transition to calm is a little too
  fast, let it be more natural, Currently I see the rough waves literally slow down instead of dissipating normally
  (offscreen like it should)", "progress tracker doesn't seem to have any refraction effects", "the badge thumping
  interacting with the water seems to be missing something, i can't tell what it is though", then "do another polish
  pass on the physics and water".
- Round 4:
  - The slowing down was the look's own clock (meta `clock`): when a drop ended its pace fell, and every wave on its
    way slowed where it was. The water runs on real time now (G and S such that a drop moves as it did): a wave keeps
    its speed and leaves the frame. And nothing of the moment's state is laid over waves already out: each carries
    the sound it left with, a kick's ring included; a build makes only what leaves the badge smaller.
  - The figure rings down: it is driven by what the music was over the last 3.4 s, each moment weighed by how much
    of it the water still holds (1.4 s to fall to a third). How big a moment was comes from the spectrum's own history
    (`loudness()`: calm 0.1 to 0.3, a groove 0.45 to 0.6, a drop 0.6 to 0.8 on three songs), since `u_energy` and
    `u_drop` have none. A drop's end now fades in place over two or three seconds while its rings travel off.
  - The thump: a kick strikes every wavelength (`thump()`, the bass's rise, feeds all six), so every kick sends a
    crisp ring; the dimple and the meniscus sit on the badge's edge where it is now, so the water is pushed out with it
    and heaps a crest against it; and the water's light plays on the badge's rim (meta `disc_light`, as Glasswing's
    badge light: a shimmer that runs round with the ripples, as bright as the band there, a flash on every thump;
    with the badge's own equalizer playing it is the meter's gain).
  - The clock's bead is a drop of amber oil, a lens: the floor magnified and upside down through it, the light it
    gathers in a thin crescent on the far side, the overhead lamp's catchlight and an arc of the ring lamp on the near
    side, a Fresnel rim, a meniscus, a ring of shadow on the floor, and its own capillary ripples on every kick (they
    bend the light round it). The drawn Kelvin wake is gone.
  - Checks: `qa` Deep Territory: flash 1.0, over, dark and fog 0, jump 3.7, drop/x 1.44; Break The Sky: flash 1.0,
    jump 3.7, drop/x 1.33. Acceptance ALL PASSED, API OK.
- Draft 4: Deep Territory, High, the equalizer playing, seed 0.37. The owner: "i liked the previous look of the
  progress tracker, just move it under the water so it has refraction", and "once that's fixed i think I can accept
  it".
- Round 5: the tracker is the earlier one again (a small warm light, a ring of shadow round it, two fine arms of light
  behind it at Kelvin's angle), now on the pool's floor: it is drawn where the eye's ray, bent by the surface, meets
  the floor (x + KF g, as the cover), so every wave over it moves, stretches and splits it. The amber bead, its own
  ripples and its lens are gone.
- Then, on draft 4's outro: "it got 'too still' even though there were quiet sounds still playing". There was no
  bass (the long waves' band), and the quiet pads and bells came out of the steep curve as a few pixels of motion.
  Now every wavelength answers the whole sound of its moment too (`loudness()`), anything audible keeps the water at a
  gentle floor of motion (the steeper curve above it, so grooves and drops are as they were), each soft note's attack
  sends a ring on top (`chime()`: the mids' and highs' rise, only where the music is quiet), the slow swell breathes
  with the sound, and the treble shimmers the reflections without needing energy. Measured as the mean change between
  frames 1/30 s apart outside the badge (`previews\cymatics_dev\motion.py`), draft 4 against now: outro 2.3, 2.3, 1.8
  against 4.0, 3.4, 2.4; intro 2.5 against 5.1; groove 6.9 against 8.8; drop 10.4 against 11.6 (draft 3's outro
  was 1.7 to 1.9).
- Draft 5: Deep Territory, High, the equalizer playing, seed 0.37. The owner: "calm parts need to be just a tad
  lighter, not that much, outtro is better" (they confirmed: calmer water, not a brighter picture).
- Round 6: the floor of motion for anything audible 0.45 to 0.30 (it is what moved the intro's pads), each soft note's
  ring 0.9 to 1.25 (it is what moves the outro's bells). Motion: intro 5.1 to 4.3, outro 4.0, 3.4, 2.4 to 3.7, 3.3,
  2.2, groove 8.8 to 8.4, drop 11.6 to 11.5.
- Draft 6: Deep Territory, High, the equalizer playing, seed 0.37. The owner: "looks good release it". Accepted and
  released in 0.1.0.61 as a Default look (role `optin`). The same day the owner: "Glasswing and Cymatics need to be
  groups with the non default styles not default styles": both are role `pick` now, under Pick only, and Fits each
  song never chooses them.
- Stills and scripts (git-ignored): `previews\cymatics_dev\` (`see.py`: stills with a badge, `EQ=1` plays its
  equalizer; `covers.py`; `standard.py`, `high.py`: the drafts; `cymatics_round1.glsl` to `cymatics_round6.glsl`: the earlier drafts' shaders; `motion.py`: how much a look moves).

## Dandelion, Opus 5.5's look (2026-12-15): rejected

A dandelion clock of light round the cover: every seed a band on a spring, seeds let go and fly, a drop's gust
blows half the head away. The owner, on the Standard draft of Deep Territory: "eh bad idea, rejected". Removed the
same day; the scene is in git history (d67bf75).

## Audio timing (2026-12-14, `docs/AUDIO_TIMING_PLAN.md`; released in 0.1.0.60)

- Review corrections (`docs/AUDIO_TIMING_REVIEW.md`; the plan's "Corrections after review"; one commit each). The
  benchmark scores the finder's own times once and each video's own frames, with an integer frame oracle, pins from
  their milliseconds and the approval round trip (`tools\drop_score.py`; `tools\drop_rules.py` switches each finder rule
  off in turn). Every event goes on its frame once from its own integer count (`analyze.frame_at`; `drop_part` keeps
  each start and end exactly in "exact"). Keeping the finder's drops saves the snapshot of their ticks with the list
  (`user.json [found_drops]`, `preview.kept_drops`, the editor's `Mark.kept`): They're right and Use what the finder
  found change nothing in the picture (37 of 37 songs, 60 and 30 fps); an edit makes that drop the owner's and works
  out the one before it again. Kick and badge decisions come from each hit's own 240 Hz tick and the 60 Hz bass: 0
  differences between 60 and 30 fps on 37 songs; at Standard, against before, 209 of 6315 kicks' camera weights
  changed (51 by 0.15 or more: the exact time near the 50 ms beat edge, and Beyond Gravity's and Skyward's stretches
  with no clear beat now counted as on it), and the badge's kicks at 56.80 and 72.65 s on Unseen (Halloween Edition)
  are still there. Scores: source and 60 fps 74 of 76 with the ring, 3 false; Draft 73 of 76 and 4 (Above the Clouds
  140.73 lands 103 ms late on its frame grid); soft 12 of 15 of 24. Soft drops on fresh songs: not validated (needs
  songs marked by ear first); no detector change made (the plan says why). `_CACHE_V` and `ANALYSIS_V` 19.

- One analysis for every output: `analyze.listen` runs at `RATE` (60) whatever the quality; `drop_part` finds the drops
  on it (seconds: an automatic drop at its tick to the millisecond, a pinned one at its own time); `project` puts both
  on a video's frames (`frame_of`: nearest frame, halfway forward; envelopes built on the projected frames; spectrum
  history in seconds; mood measured on 60 fps, `Features.at`). `preview.heard` caches one listening per file and trim,
  `preview.analysis` the drops per list (renders too: `pipeline.prepare` passes the job's own settings; a cache that
  cannot be written only costs the analysis again). Cold 3.8 s, a warm change of quality or list 0.15 s (Deep Territory).
  `_CACHE_V` 19, `ui/src/cache.rs` `ANALYSIS_V` follows it (a test checks).
- Exact placements: the 70 ms hit search in the pinned path is gone; the editor keeps its 120 ms snap (Alt, typing and
  nudges do not snap), saves to the millisecond (`64.05`, `"61.735 soft"`; old lists read and write back unchanged),
  and refuses a drop after `timeline` `last` (the last 2 s, where none is drawn; `api drops` refuses it too).
- Rings: `gl.hit_table` gives each main drop one ring born on its impact's frame, on the hit there or on a ring-only row
  (no camera kick, push or badge pulse; a drum within 50 ms lends its softness and keeps its own time and weight).
- Beat: `analyze.beat_map` (`Beats.on/offset`) is the one beat query of `_drops_from` and `hit_table`, each on its own
  drums. Steady songs keep their grid; Beyond Gravity and Skyward have sections whose hits sit 30-45 ms off the grid
  and get local beats there (their strong hits on the beat: 0.90 -> 0.95 and 0.41 -> 0.59). No drop moved.
- Finder (switches in analyze.py): a moved drop starts where its arrival begins (`ARRIVAL_ONSET`; Nova Horizon
  2:20.08), a bright return after 5 s is main (`NEW_GAP`; Velvet Eclipse 1:19.7), dark returns between drops are soft
  (`SOFT_RETURNS`; Skyward 1:22, Feather Light 1:42, Beyond Gravity 1:26; one false: The Infinite Inside 0:49.3), a
  bass-light chorus that repeats a drop is a drop (`CHORUS_REPEAT`; Weightless 0:41.2), the music back after a break of
  1 s or more inside a drop is soft (`RETURNS_INSIDE`; Unseen (Halloween Edition) 1:09.4, 2:10.3), a pre-drop as bright
  as a drop does not make the next one main (`PRE_DARK`; Weightless 1:24.0 soft), out of near silence straight to the
  plateau is an arrival (`PLATEAU_ARRIVAL`; Before We Fall 1:06.5), a sustained lift inside a drop is soft (`LIFTS`;
  Unseen (Halloween Edition) 1:01.7, 2:01.7, 2:24.9; also four lifts not in the lists, no rings). All but the first
  three rest on one song each and have their own commits. Every automatic drop has a confidence (`doubt`: strong, or
  check with a reason); `api timeline` `found` carries it, the editor shows an amber mark and the reason on the
  finder's own marks only. Check drops are wrong 11 of 32 times, strong ones 3 of 52 (tuning songs).
- Score (`tools\drop_score.py --songs <Static Trapeze> --songs <Sky Unfurled> --settings <installed user.json>
  --labels <frozen.json>`; 37 of 38 songs, A World Awakening missing): 60 and 30 fps alike, 74 of 76 main drops with
  the ring (was 70 at 60 fps, 45 at 30), 3 false rings (7; 31 at 30), soft 12 of 15 of 24 predicted (2 of 15 of 10);
  pinned: 0 drops off their frame (2 at 60, 22 at 30), 0 rings off their impact (14). No correct detection lost at
  either rate; every new ring is on a main mark; the plan's 27 regression checks all pass. The held-out quarter was
  looked at while the rules were made, so it is not a clean test.
- Still wrong: main drops missed at Aetheric Horizon 0:26.9 (a dark start out of near silence) and Beyond Gravity
  1:53.0 (the finder takes the restart at 1:54.2); false rings at Beyond Gravity 1:54.2, Feather Light 2:09.0 and
  Skyward 1:36.1; soft drops missed at Unanswered 1:53.0, Unstoppable 1:23.3 and Where the Sky Breaks 2:13.8; soft
  drops not in the lists at Aetheric Horizon 1:49.7, Break The Sky 1:46.2, Cosmic 1:33.4, Gold to Silver 1:04.8 and
  2:18.4, High Altitude 1:19.7 and 2:24.7, Shadow & Light 2:22.8, Skyward 0:54.5, The Infinite Inside 0:49.3 and
  Weightless 0:54.9 and 1:08.6. Details: `docs/AUDIO_TIMING_PLAN.md`, "Results".- Checks: selftest, acceptance (new: 5c timing, 5d beat, 5e returns, 5f lifts), api_test, cargo test (94), `qa` of every look the app offers
  (17) on Break The Sky, Sea of Glass, Unseen (Halloween Edition) with the owner's list (all inside the limits: worst
  2.0 flashes a second, Cubes; Default v4 and Nebula at most 1.0); the 64.050 s test on Deep Territory in a
  scratch profile (saved, reopened, frame 3843, ring on it); the badge's kicks at 56.80 and 72.65 s on Unseen (Halloween
  Edition) are there at 60 and 30 fps. Screenshot: `previews\drops_confidence.png`.


## Glasswing (`default_v4`; "Default v4" until it was finished) (2026-12-14; GPT 6.3 Astra's look, finished here; released in 0.1.0.60)

The owner asked Codex (GPT 6.3 Astra, Max) for "a 'default v4' music visualizer style option in waveform that shows
off all your capabilities", with a standard-quality draft of Deep Territory to look at each round. Its second session
was cut off in round 3 and the owner asked for it to be finished here ("can you finish the glasswing tweaks?"; the
sessions: `%USERPROFILE%\.codex\sessions\2026\12\14`).

- The badge's equalizer (mode 2) is a choice per song now (2026-12-14, the owner: "it should be off by default for all
  4 anyways since others will be using this app", and "that special option should be under colors not settings"): the
  song's own colours' "equalizer" (`cover.tuning`), the Colors sheet's "Play its equalizer" beside the badge choice
  (shown for Settings' logo when the engine's info says it has the printed bars, `badge_has_equalizer`, and for a
  picture chosen for the song; never for its cover or WaveForm's badge). `meter` lives in
  `lib/common.glsl`; Emblem, Default v2 and v3 play it too (`disc_meter`); off, Glasswing lights every badge its own way
  (mode 1).
- A badge a song picks in its Colors sheet (WaveForm's or a picture; its tuning's "badge") is in every look since
  2026-12-15 (the owner: "Songs that pick it"): in a world's disc, or where a `"cover": "world"` scene paints the cover
  (`u_art`, `cover.dress`). A song left "As in Settings" keeps its cover in the worlds; the badge's equalizer never
  plays there. The app's still key has `cover.py`'s time, so stills made before a change to it are made again.
- The sheet is "Appearance" since 2026-12-15 (button `Appearance…`; user.json keeps `colors`): it gained "The cover
  behind" (the owner: "most art is square and tops and bottoms get cut off a lot ... stretch to fit like current, and
  crop to fit (black bars on sides), and options in between, with vignetting"). The song's tuning has `fit` (0..1:
  Fill, as the looks were made, to Whole) and `vignette` (0..2 times the look's own; `cover.framing`). Fit is baked
  into the channel looks' backdrop (`cover.backdrop`, edges inside the frame fading over `FEATHER` of its height), so
  the seven looks round a badge need no shader change; `cover_stage` (only the test worlds use it) reads it as
  `u_cover_fit`. The vignette is `pow(vignette, k)` in `post/composite.glsl` (`u_vignette_k`). Scene meta gets
  `"backdrop"` worked out (`gl.scene_meta`), and the sheet says when the look shown has no cover behind it.
- Brightness of the cover behind (2026-12-16, the owner: "can cover art brightness settings be added to 'appearance'
  for styles that support it?"): `brightness` in the song's tuning (0..2, 1 as made; `cover.framing` gives
  `(fit, vignette, brightness)`), slider "Brightness" between Size and Vignette. The engine sets `u_cover_light` only
  for a `"backdrop"` look (1 for every other, so a world's own ghost of the cover never changes); `common.glsl`
  `art_soft` multiplies the cover by it and `art_cap` moves its cap with it (two calls, so at 1 the cap stays the
  caller's constant), so the capped cover scales whole, highlights too. All seven channel looks sample their backdrop
  through `art_soft` and cap it with `art_cap`, so no scene changed. Measured (640x360, synthetic cover): at 1 all
  seven identical to the bit with before; the light round the badge at 0.5 / 1.5 times 1: Emblem 0.80 / 1.23, Default
  v2 0.72 / 1.32, v3 0.61 / 1.46, Glasswing 0.74 / 1.29, Cymatics 0.72 / 1.24, Voltage 0.82 / 1.20 (the arcs are most
  of its light), Magnetar 0.90 / 1.09 (its own log curve on the cover). Acceptance "5i cover fit" checks it.

- `shaders/scenes/default_v4.glsl`, role `pick` (Look, Pick; a Default version until 2026-12-15): fins of curved
  glass round the badge (the live spectrum, bass at the top), two wings of light that carry the last two seconds of
  sound outward and unfold on a drop, and a bead of light round the badge as the song's clock. Round 1 (08d721d), the
  owner: "looks good."
- Round 2, the owner: the badge and its bars "uncanny like a screenshot, but moving"; the wing trails' "physics don't
  flow correctly"; the tracker's lens flare "a little much"; "let's make it look more alive". Codex: the badge is lit
  by the music (meta `"disc_light"`: the scene writes a light map in the pixels behind the disc and `composite.glsl`
  applies it to the badge alone; `docs/SCENES.md` 1b), the fins bend in groups, the wings read the spectrum's history
  through a cubic (a corner at 1:09 went), the flare is a small ember that sheds sparks. Draft:
  `D:\Shared\Deep Territory (Default v4 - Glasswing II).mp4`.
- Round 3, the owner: "I really like the equalizer inside the badge! excellent idea, just needs more tweaks and polish,
  the vertical height of the bars shouldn't be limited by the 'template' height ... thin needles of light on the
  'empty' parts of the bars, get the exact fill right and we are golden". Glasswing II lit the bars printed on the
  StaticTrapeze badge: a bar could not be taller than its print, and the light's bands ran across the printed bars'
  edges (the needles). Now `meter()` hides the print under a dark plate and draws the equalizer itself: 23 columns
  then, 27 since round 4 (bass in the middle), and their reflection; each column reads one band and has one level
  across its whole width; the same scale in every column, up to 18 rows, the outer ones eased down so that no bar
  runs into the badge's own ring;
  an unlit LED is faint dark glass; a lit bar spills a little glow that ends inside the gap beside it; in a small
  picture (the app's 640x360) the rows merge into whole bars. Wings, fins and tracker are as in Glasswing II.
- Measured (`tests\acceptance.py` 5b at 1080p; `previews\glasswing_meter\exact.py <w> <h> <samples>` at any size): on a
  dark badge, where all the light is the meter's, with staircases, every other column and random spectra, every
  column is lit from the bottom up with at most one LED coming on at its top, and nothing is lit outside the lit LEDs
  but their glow (24 of 255 one pixel away, 0 at five; 1080p, 1440p x2 and x4, 4K). The test fails when a column's
  level is made to vary across its width, which is what the needles were.
- Checks: acceptance ALL PASSED, API OK, `qa` on Break The Sky and Deep Territory (0.5 flashes a second), 234 frames at
  13 seeds fully visible, the StaticTrapeze badge in six covers' colours and its own, WaveForm's badge and a cover in
  the disc (both as before), the lyrics layout.
- Draft, round 3: `D:\Shared\Deep Territory (Default v4 - Glasswing III).mp4` (Standard, 1440p60, the StaticTrapeze
  badge, seed 0.37 as in the first two). The owner: "ok good job."
- Round 4, the owner: "now can we have the slow wing flow in calm parts like v1 does?" and "also add a few more bars
  inside the badge, you are missing some".
  - The wings. The first version ran them on the musical clock (slow while the music is calm); round 2 put them on
    real time, so that shape, light and sound travel together, and with that they moved at a drop's pace all the time
    (in the intro their folds turned over in 2 s; in the first version in 12 s). Now the look has a clock of its own
    (meta `"clock": [0.094, 0.201, 1.0]`, `gl.clock`, `u_clock`): outside a drop it runs at the first version's pace
    (0.17 of real time in a calm passage, up to 0.42 in a loud one), inside a drop at 1, easing over as the drop comes
    (half a second) and goes (about 4 s). Every part of a wing is still a function of the moment it set out, now on
    that clock, and reads the sound of that moment through the clock's own history (`u_clock_ago`, `clock_age` in
    common.glsl), so nothing slides or stretches when the pace changes; sound older than the spectrum's 4.27 s
    settles to those seconds' level. In a drop the wings are as in Glasswing II and III (the same formulas at pace 1).
  - The bars. 27 columns where there were 23 (the print has about 27): two more on each side, short ones, as the
    ring leaves them 9 and 5 rows (`M_COLS`; the rooms are 18 x 9, 16, 14, 12, 9, 5). The easing of the outer columns
    is now `room * (1 - (1 - level)^(rows / room))`: the old one overshot a column with under half the rows (it lit
    6 rows of 5 at middle levels; `exact.py` found it). And the rails' glow is in front of the LEDs, not behind: in
    the reflection's first row a lit LED was darker than an unlit one standing in that glow.
  - Checks: acceptance (5b with 27 columns and every row, new 5g: the clock, its history, and that the wings and
    nothing else move with it), API, `exact.py` at 1080p, 1440p and 4K, four frames 0.15 s apart in calm passages and
    drops against the first and third drafts (`previews\glasswing_wings\motion.py`).
  - Draft: `D:\Shared\Deep Territory (Default v4 - Glasswing IV).mp4` (Standard, as the others; 0.5 flashes a second;
    `check_output.py` passed; in its intro the wings hold their shape over half a second as the first draft's do,
    where the third draft's turn over: `previews\glasswing_wings\motion_12s_v1_III_IV.jpg`). **Waiting for their
    verdict on it.**
- Left as Codex made them: the reflection answers the bars 70 ms later (in Glasswing II too; the owner did not mention
  it), and the two halves are mirror images.
- Not handled: the plate, the rails and the pitch are the StaticTrapeze badge's own (the shader's `M_` constants;
  `cover._stacked_bars` decides whether a badge gets the meter). Another logo with an equalizer above and below its
  name would get this badge's layout over its own print.
- Stills and checks: `previews\glasswing_meter\` (git-ignored): `gw.py` (the badge at times, with made-up spectra, in
  consecutive frames), `palettes.py`, `exact.py`, `standard.py` (renders the draft), `check_output.py` (checks it
  against the FLAC); `previews\glasswing_wings\`: `motion.py` (frames 0.15 s apart for the eye), `clockcheck.py`,
  `flowrate.py`, `v1.glsl` (the first version). Songs: `D:\Music\Music\Static Trapeze`.


## Fountain, Opus 5.5's signature look (2026-12-12, not committed)

The owner asked Opus 5.5 (Max) for "a music visualizer style option ... that shows off all your visual 2d/3d/audio
capabilities", "something we could have never imagined", and "good enough to be the default"; a standard-quality
draft of Deep Territory to look at. (Other models' answers to the same brief: `emberorrery`, `singularity`.)

- `shaders/scenes/fountain.glsl`, role `pick`, `"cover": "world"`: a fountain show on a lake at night, the cover
  projected onto a fan-shaped water screen in the middle. The main row of jets either side is the equalizer (bass
  beside the screen); every jet is traced back 3.6 s through the spectrum history as ballistic water (gravity 36 m/s/s),
  so surges race up it and its top falls no faster than gravity. Calm: only the bass jets play; build: jets sink, the
  curtain in front of the screen rises; drop: shooters (connected columns with a head that bursts into a plume),
  searchlights, lamp colours turn. Kicks: lamps and a slight lift of the picture. Clock: a sky lantern. The lake
  reflection is traced, softened by the ripples (`g_bly`), and the picture's reflection is blurred past reading.
- Lamp colours: `lampc` turns the cover's one-hue palette into a family (warm covers toward rose only). `u_seed`
  picks 16, 20 or 24 jets a side and the row's skyline (falling, arch, swell).
- Checks: `qa` on Break The Sky, Deep Territory and Sea of Glass: flash 1.0, over% 0, dark% 0, fog% <= 0.1, jump
  <= 12.7, drop/x 1.8-2.2. 22 ms a frame at 1440p with 4 samples. `check_scenes()` [] and `tests\acceptance.py`
  ALL PASSED. Glows are drawn only from the five nearest jets and never wider than a gap, so no glow has a hard edge.
- Songs for stills: the songs folder is empty here; pass the file, e.g. `--song "D:\Music\Music\Static Trapeze\Deep
  Territory.flac"`.


## Eight circle looks from the owner's mockups (2026-12-10, released 2026-12-11)

- `opal, galaxy_bloom, screenprint, ferro, crystal, waveflower, holosphere, neon_vinyl` (`shaders/scenes/`), role
  `pick`: built from eight mockups the owner sent, reworked by the art director, then a final review against the bar the
  owner set ("polished at least on the level of default v1 v2"). It fixed opal's black wedges at seeds above 0.72 (a
  NaN, see `docs/SCENES.md`), kept screenprint's outer rings printed in quiet passages (it shrank to a small record),
  made crystal's gem read as a stone (white, near black and fire, not a tinted mosaic) and ferro's metal dark chrome,
  and replaced every `pow(x, 2.0)` with a square. All pass `qa` on Break The Sky and Sea of Glass, a sweep of 11 seeds
  for black pixels, and run in 8 to 18 ms a frame at 2560x1440. Side-by-sides with the mockups: `previews\new circles\`.
- 2026-12-11 (0.1.0.37): back to testing, role `test` (not in the app; `stviz.preview` still draws them). The owner:
  "also remove the (new) visualizations, they should still be in testing as they still look pretty bad". Ids and
  files kept: a video's sidecar may name one. Role `pick` again only when the owner says they are ready.
- 0.1.0.33: the owner, on my offer of the Defaults' soft cover backdrop: "yes do that, every visual needs the cover art
  in some way", "and if the scene needs anything else". All eight have `cover_stage` (common.glsl; screenprint a halftone
  of the cover instead). Five world scenes show the cover only in their disc (clouds, eclipse, mandala, ocean, saturn):
  asked the owner before changing them (eclipse and clouds are favourites).

## A song's own colours, the queue, Cubes (2026-12-11)

- 0.1.0.36: a song can wait in the queue more than once (the owner: "I should be able to queue multiple styles of the
  same song ... we need to have both options"): Update in queue / Add another. A second entry goes with redo "new".
- 0.1.0.37: the eight mockup looks went back to testing (role `test`).
- 0.1.0.38: Colours per song (the owner chose "Both": source and sliders, and each colour by hand; and "You build it
  directly", not the art director). user.json `colors`, `stviz.api colors`, `cover.tuning/tune/look_colors`, used by
  renders (sidecar `own_colors`) and stills; `docs/UI_PLAN.md` section 5 has the sheet. Hue and vividness keep each
  colour's Oklab lightness, so the flash and fog the looks were tested with hold; colours picked by hand may not (the
  sheet says so in amber, and every render measures its flashes).
- 0.1.0.38: Cubes, "specifically the normal kick beat jolts, soft and main drops are totally fine": the camera's step
  forward on each kick (`u_kick_acc` in its z) is gone, and a scene's `post.punch` (new, default 1) scales the house
  zoom on kicks; Cubes has 0. The drop's zoom (`punch_impact`) is unchanged. Its speed on a kick was up to 2.7x its
  median, now 1.3x (the flow's own). `qa` on Break The Sky passes (flash 2, jump 11.9, drop/x 1.49).

- 0.1.0.59: a soft drop the owner added to Unseen (Halloween Edition) at 2:24.9 was "extra flashy": its first frame went
  32 to 66 and back (their render, measured), the ease only starting a frame later. A drop's start is kept in seconds to
  3 decimals; 144.867 is frame 8692 (144.8667 s), so `soft_drop_start` (seconds then) did not count it on its own first
  frame, and that frame had the full flash. Now in frames (`round(a * fps) <= i`); acceptance `test_selection` checks a
  start rounded each way. The drop re-measured: 41 to 56 over 10 frames, no spike.
- 0.1.0.58: Nebula's soft drops come in gradually (the owner: its soft drop's flash "should be more soft/gradual"; on my
  offer of every look's soft drops, "only for nebula"). Measured on Skyward's soft drop (82.33 s): luma 19 to 64 in one
  frame, the engine's flash (`u_flash`, impact^6: exposure x2.5) about 25 of it, the drop light (`u_drop` in 0.06 s,
  Nebula's `u_impact` terms) the rest. Meta `soft_rise` (seconds; `gl.soft_drop_start`, `Engine.frame`): on a soft drop,
  impact and drop ease from their values on the frame before it to their own over that long (big follows), and the
  build lets go over it, so the world's light, the flash, bloom, fringe and drop zoom all swell in. Eased from 0 first:
  a soft drop 1 s after a drop section dipped 10 % (its light still fading) before the swell. Nebula 0.35 first (luma
  rose 19 to 40 over 20 frames, no white peak): the owner, after a draft, "too soft", "and a tiny bit more brightness".
  Then 0.1 (31 to a peak of 52 over 8 frames on Unseen (Halloween Edition) 69.43; it was 63 in one frame): "too
  quick". Released at 0.175, the owner's pick after the draft: 30 to a peak of 47 over 13 frames, then a main drop's
  fade (timed from the drop's start, so a longer rise gives a lower, shorter peak). Main drops untouched. Also: a song whose only video is another one of it ("Unseen (Halloween Edition)
  (Nebula).mp4") counts as made (`config.made`, used by `api._world` and the runner); only a look's name counts in the
  brackets, so a song like "Unseen (Halloween Edition)" is not Unseen made again (acceptance `test_selection`). Drafts
  for the owner before release, whole songs in `D:\Shared`: Unseen (Halloween Edition) in Nebula, standard, rendered in
  a scratch engine folder with the app's user.json (their drops: main 48.02 and 108.0, soft 61.73, 69.43, 121.73,
  130.30; the song moved to `D:\Music\Music\Sky Unfurled`).
- 0.1.0.57: Ends now in the timing editor (the owner, on Unseen: "i have no option to make some lyric sections longer,
  so they still disappear too fast"). The video clears a line 1.5 s after its end when the next is over 4 s away
  (`lyrics.parse_lrc`), and the end came only from the listening (Unseen's "not tonight": end 28.5, gone at 30.04, next
  line 33.07) or from a guess of 0.42 s a word. `E` / Ends now sets the selected line's end at the playhead - 0.06 s
  (`set_end`: at least 0.3 s after its start, not past the next line shown; its mark goes). `hand_lrc` keeps an end
  only with a time for every word, so a line without them gets them spread over it by length (`spread_words`, as
  `lyrics._estimate`). It's right moved to the row over the lines, beside Next, to make room (the bottom row fits at
  the window's minimum, 796 px of editor). Checks: cargo test (`ends_now_keeps_a_line_until_it_has_been_sung`),
  hand_lrc -> parse_lrc on that line (on screen to 33.07, end read back), a screenshot of the editor.
- 0.1.0.56: a ring choice per look (the owner: "an option for different circles for ones that use them, like to be able
  to choose circle_spikes for clouds"). The Look column's pictures drew a world's first ring (`preview._ring`, auto)
  while a render picked one by the song's energy (`looks.pick_circle`): Unstoppable showed clouds with spikes and was
  made with bars. `look.rings` ({visual id: style}; user.json, `config.toml` `rings = {}`) is that look's ring when its
  scene lists it, in renders (`pick_circle`, Pick and Fits each song) and pictures (`api._still_item`); a look not in
  it is Auto, as before. The app's Ring row (`views/looks.rs ring_row`: Pick, a look with more than one ring); the
  picture key carries that look's ring. A render takes its job's `look.rings` whole (`config.merge` is deep, so a
  queued song's snapshot would not clear a ring chosen since). Each world's own list is still enforced (ocean: spikes).
- 0.1.0.56, Aurora (cbc839c): a curtain place lit only the two pillars from floor(c), leaving out the left one while its
  light there was up to about half its brightest: a hard vertical edge on the right of every pillar's glow. Now the three
  nearest. Stills before/after, qa on The Infinite Inside and Gold to Silver (flash 1.0, over/dark/fog 0, luma +1), about
  5 % more time a frame.
- 0.1.0.56, Nebula (3065fff): its drop shockwave ran on u_impact, which soft drops have too (their flash); now on
  u_hits[0], the hit a main drop starts on, same timing: a main drop's frames are unchanged to the byte (Skyward 41.4 s),
  the soft drop (82.33 s) has no ring. qa Skyward: flash 1.0, over/dark 0.
- 0.1.0.55: lyrics while a render runs (the owner: "when a render is running I can't work on other videos like checking
  lyric timings", and a warning mark that stayed on a song whose timing they had checked). Time them now/again and Forget
  my timing are no longer off during a render: both writers keep a timing that changed while they listened
  (`timing.write_if_unchanged`, the render's `prepare` too). The mark with no line to check was `lyrics_unmarked`, a
  timing by listening from before rules 3 (11 songs of the installed copy): checking it changed nothing, so nothing was
  saved, and a render timed it again (`timing.stale`). The editor's They're right (`Editor::keep_as_checked`) saves the
  lines as they are as a timing by hand. Checked in a scratch engine folder: saved as hand, `info` unmarks it, `stale`
  false; a screenshot of the editor; cargo test (`theyre_right_keeps_a_timing_by_listening_that_marks_no_doubts`).
- 0.1.0.54: responsiveness, second round (same request). Same bytes again, checked against 0.1.0.53 side by side
  (every engine command, 26 stills, the analysis on 7 songs x 4-5 drop lists, `enlarge` at 4 sizes x 3 covers). The
  picture lane's `stills` process now stays from song to song (the engine and its compiled scenes kept; another song
  resets only the song's state in `_still_setup`) and a spare one waits ready (`engine.rs`: `spare`, the first started
  with the engine; a busy process is killed on a song change and the spare takes over; `processes` lets Stop end idle
  ones too). Idle, a `stills` process warms itself (`_still_warm`: the engine, then each scene compiled, a request
  first). It reads stdin with `os.read` only when `PeekNamedPipe` says a line has come (`_Lines`): a thread blocked in a
  read of stdin hung the process, as Windows holds every DLL load (numpy's, the GPU driver's) until such a read
  returns. A batch makes the other kind of cover picture than its first picture's on a thread meanwhile
  (`_make_ahead`; a world's enlarged cover, a Default look's backdrop and badge). Per picture: the beat grid is kept per
  hits (`analyze._GRIDS`; hit_table was rebuilt whenever two looks' softness differed, 0.1-0.5 s each) and its scan runs
  on threads; the palette is kept per song (`preview._pal_hex`). Analysis 5.6 -> 2.4 s: `listen` runs the picture's
  hits, the short-window STFT and the oscilloscope low-pass on threads beside the long window; `_stft` chunks on
  threads (strided frames, no index array); `_fine_curves` perc beside the low curves; `_band` builds the long FFT's
  filters only where they are not 0; `_env` follows a 1-D curve in Python floats rounded as numpy stores them
  (`_env_line`). `enlarge`: its blur beside the rank filters, the rest in row bands. Measured (app start to pictures,
  screenshot mode, own LOCALAPPDATA, against 0.1.0.53): Default first 3.4 -> 2.5 s, all 3.8 -> 2.9 s; Pick 6.3 ->
  4.3-5.0 s; a song switch in a warm process 1.9 -> 1.3-1.5 s for 3-4 looks; timeline of a new song 5.4 -> 3.7 s. The
  window's own frame costs 0.5-1.3 ms (measured headless, release). Checks: selftest, `drop_score` 71 of 76, acceptance,
  api_test (the lane's protocol), cargo test, the ignored engine tests (the lane test now covers an idle song switch, a
  busy one through the spare, Stop with idle processes).
- 0.1.0.53: responsiveness (the owner: "work on responsiveness and optimization on this project, anything that isn't a
  full render", "we do not want to introduce any bugs"). Every change gives the same bytes as before, checked against
  HEAD's code side by side (scratch engine folders): `cover.backdrop`/`recolor`/`enlarge` on all 40 covers, the analysis
  on 7 songs x 4-5 drop lists, every engine command's answers and 26 stills. `cover`: the 8-bit decode from a table,
  `_in_gamut` works again only on the colours still off screen, the min/max filters in numpy, backdrop and recolor in
  bands of rows on threads (`_by_rows`), `dress(memo=)` kept per song by `preview.dress` (LRU 16; uploads skipped when
  the engine holds that picture). `analyze_pcm` = `listen` (Heard: all but the drops) + `with_drops`/`drop_part`, and
  `_fine_curves` makes its long FFT once. `preview.features` keeps `heard-<key>.pkl` (the song, once) and
  `drops-<key>.pkl` (each drop list, small); the old whole files are still read; files read are touched, and analyses
  unused for 60 days (and stale .tmp) go (`_prune`): the old layout added 50 MB per drop list, never deleted (1.7 GB in
  the installed copy). A fresh analysis returns the float16 PCM a cached one has: a song's stills no longer depend on
  whether its analysis was just made. `_CACHE_V` stays: nothing computes differently. `api`: `_world` imports nothing
  heavy (audio, drops 0.6 -> 0.2 s), covers and the first `info`'s ffprobes on 6 threads, colors reads the cached cover,
  and `stills`: the app's picture lane keeps one process per song (`engine.rs` StillServer; it ends on another song,
  stop_stills, 90 s with nothing asked, or a failure; config, the song file, its analysis key and the shaders are
  checked each batch). Measured here (the app in screenshot mode, own LOCALAPPDATA): a song's Pick gallery 60 -> 8 s
  (77 -> 21 s with its first analysis), Default 45 -> 4.5 s, a second batch of a song 0.3 s, a batch after a drop
  change 43 -> 3 s, info cold 4.6 -> 2.0 s, covers cold 9.7 -> 2.8 s. Checks: selftest, `drop_score` 71 of 76 (as
  before), acceptance, api_test (now with the lane), cargo test, `the_picture_lane_keeps_its_process_for_the_song`.
- 0.1.0.52: encoding on the graphics card ("let's add this as an option in settings GPU transcoding. I just want to
  make sure that the four quality presets have the same or better quality than the CPU encoding", "make sure it supports
  Nvidia and Intel gpus"). Settings, Encoding: `video.encoder` cpu|gpu. `stviz/encode.py`: GPU_ENCODERS (h264_nvenc,
  h264_amf, h264_qsv, each with a best and a plainer mode), `gpu_encoder()` tries them in that order and takes the first
  whose 1 s test encode decodes right (PSNR > 30: AMD's HEVC/AV1 "high_quality" usage wrote green/empty files on the
  2026-12 driver, silently), `video_args()` (also `tools/encoder_check.py`'s). Every frame one QP (NVENC/QSV I/B
  factors set to 1). config.toml per preset: `gpu_qp` draft 14, standard/high/4k 18; `gpu_size` 3.7/3.2/3.2/3.1 (size
  estimate). Measured (`tools/encoder_check.py`'s method, lossless 8 s references of The Infinite Inside round its
  drop at each preset, Emblem/Nebula/Ocean): the coarsest QP as good as x264 CRF 16 on VMAF mean, VMAF worst 1 %,
  dark-area PSNR and dark-area grain kept (within 0.01). VMAF alone passed QP 20 everywhere; the grain is what binds
  (draft Emblem ties x264 at QP 14). Pipeline: `render_song` wraps `_render`; a GPU encoder that stops or exits badly,
  or a file whose 12 sampled frames' 16x9 luminance differs from the rendered frames' (`_decodes_as_rendered`, > 12
  cd/m2; good files 0.1, a broken one 23+), raises BrokenVideo and the song is made again on the CPU
  (`stats.encoder_note`, the done event, the finished row in amber). The sidecar records `encoder`. AMF will not start
  below ~384 px wide (acceptance 6b renders 640x360); AMD's driver crashed once (0xC0000409) in the measurements, not
  again on the same clip. NVIDIA and Intel are unmeasured (no such card here): same QPs; `python
  tools\encoder_check.py <song>` measures any card. Real renders (the 52 s synthetic
  song, CPU -> GPU): High Default v2 49 -> 43 s, Nebula 139 -> 135 s; 4K Default v2 140 -> 87 s, Nebula 227 -> 162 s;
  sizes 2.8-3.3x. At 1440p the render, not x264, is what takes the time.
- 0.1.0.51: per-song reactions ("'How the picture reacts' settings should also be allowed per song under 'colors'
  button fix spelling lol"). A song's `colors` entry may hold `react` {camera, kick_light, flash} 0..2 (`cover.tuning`;
  not a recolouring: `recolored` ignores it); `cover.reacting(cfg[react], own)` is `Engine.react` in `pipeline` and in
  `preview.dress` (stills, from `a.tuning`). The Colors sheet's left column has the three sliders under the badge choice
  (`colors::REACTIONS` names them for both sheets; `views::percent_slider` draws both, named for accessibility on the
  rail, and reports double-clicks itself: egui's slider senses drags only, so Settings' "double-click for 100 %" never
  worked on the rail until the screen test clicked it). Visible "colour" is "color" everywhere (app, engine messages,
  README, CHANGELOG); code comments keep their spelling. Checked: `mod screen` clicks each slider at a value, Use
  Settings', double-clicks, and the sheet fits 1180x760; UI Automation in the built app set a song's camera to 1.5 and the
  engine saved it to that song only.
- 0.1.0.50: Ocean, "make sure the ocean boat is at least 1px into the water across the whole song": the hull's SDF
  goes on `sunk = 0.0015 + 2.5 px` under its waterline (it rides +-0.0015 on the swell; the edge is 2 px soft), so
  its solid dark reaches 1.5 px under the horizon at the top of its ride (rays meet the water from <= 0.25 px under
  it, at 4K), at any resolution. Measured: no row of sky under the hull in 103 frames across a song at 1440p
  (every quarter of the ride, kick-zoom frames too) nor at the ride's tops at 720p and 4K; the old hull had one at
  every top.
- 0.1.0.49: "i can only mouse select ones to the right of selected" (the Quality row). `views::segmented` made its
  segments' Ids from `ui.scope_id()`, which sibling Uis share in egui 0.38: the Render and Look columns (both
  `App::column`) gave Quality's Draft/Standard/High the Ids of Look's Fits/Default/Pick, drawn later, which took their
  clicks and accessibility names; 4K (a fourth) had no twin. Now the Ids come from the row's own automatic Id; the
  Settings rows too. `main.rs` `mod screen`: the main screen drawn whole without a window (`App::main_columns`,
  file dialogs through `views::dialog(Option<&Frame>)`), egui's own Id-clash warnings ("🔥") must be none in every
  state (Look modes, each sheet, the update banner and What's new), and every Quality and Look-mode segment is found by
  its accessible name and clicked with pointer events. Add new screens' states there.
- 0.1.0.48: Ocean, "the main drop shockwave ... doesn't look like its coming from the badge on the horizon" and "the
  little boat draws behind the circle_spikes": the front's centre FD 26 -> 160 units (starts at the horizon; its far
  side is in the mist), and the boat's pixels return alpha 0 (the world's alpha hides the ring and disc there).
- 0.1.0.47: What's new in the app ("should show a diff between current version and the version to be installed
  inside the app, not pull up github"): the update check reads CHANGELOG.md at the new tag from raw.githubusercontent
  (`update::changelog_url`, `notes_between`: versions > current, <= latest) and `whats_new_window` shows them (egui
  Modal). Unread notes never block the update. Dev aid: WAVEFORM_FAKE_UPDATE + WAVEFORM_FAKE_SINCE + WAVEFORM_SHEET=whatsnew.
  And "we also need a 4k output option": `[quality.4k]` 3840x2160 60 fps, samples 2; label "4K". Tested on a 30 s song:
  H.264 High 5.2, 3840x2160 60 fps; 2.2x High's time in default_v2, 1.8x in nebula (RENDER_X 3.8); 4-7 MB a second.
- 0.1.0.46: Ocean, "move horizon down another 9px", then "9more px": HZ -0.156 (27 px under the original -0.12).
- 0.1.0.45: Ocean, "move the water horizon down a few pixels? move up the circle a few pixels?": HZ -0.12 ->
  -0.132, disc y 0.20 -> 0.212 (0.012 p each, 9 px at 1440p; the moon's direction and reflection follow both).
- 0.1.0.44: "need the taskbar icon to show progress too": `win::Taskbar` (ITaskbarList3 through windows-sys COM,
  vtable by hand; raw-window-handle 0.6 for the HWND, eframe's own), from `App::logic` so it moves while minimized.
  Batch progress ((songs before + this song's share) / songs), red (TBPF_ERROR) after an error or a failed song until
  the window has focus. Dev aid WAVEFORM_FAKE_PROGRESS=0.4|error. Checked on the real taskbar (green 40 %, red).
- 0.1.0.43: the owner: "some kind of warning or alert icon on the drops and lyrics edit buttons to alert for any
  low confidence drops and lyric timings". The finder has no confidence measure (rules and thresholds; its misses do not
  show in the song's other drops), so the Drops mark means "not checked by ear" (`song.drops` none). Lyrics: `info`
  rows carry `lyrics_checks` (doubted lines not left out) and `lyrics_unmarked` (auto, rules < 3). `views::alert_mark`.
  The drop finder scores 71 of 76 on the FLAC files (75 of 78 on the old files; code unchanged): looked into on the
  owner's word, no action. `tools/drop_score.py` still reads config.toml's old songs folder.
- 0.1.0.42: the badge thump (the owner: "you can't see all the beats/kicks, but if there is a pause before a kick, then you
  REALLY see it"; "beat kicks are arguably more important for the zoom kick force feeling. the songs loudest kicks
  should be the biggest for sure, but a sliding scale"). `gl.hit_table` zoom: strength = 0.45 jump + 0.55 loudness of the
  kick's low end (bass peak against the song's loudest kicks); on the beat (`analyze._beat_grid`, within 0.05 s) 0.4 +
  0.6 strength, off it 0.85 strength. amp (the light) keeps the jump alone (owner: "less intense normal kick brightness").
  Measured: a beat kick in a drop swells the badge 2.3-3.0 % (was 1.0-2.3), the loudest 5-7 % as before. Not done:
  catching kicks under a held bass (on-beat hits with a 3-6 dB low rise are as common off the beat: not kicks reliably).
  Then "a tad more noticeability for kicks during loud portions, like have it contract a tiny bit beforehand", "for
  grooves and drops": `gl.dip_at` (hit_table's 8th column `wind`: on the beat, the camera's kick before it at least
  RUN_GAP back), DIP 0.15 of the kick's swell over the 0.07 s before it, gated to energy 0.45-0.65 or a drop; only
  `disc_radius` takes it (not the punch-in nor Nebula's push). The swing grows 9-11 % in drops, 6-9 % in grooves.
  Then "the issue resides in kick detection ... we are missing some kicks" (The Infinite Inside from 1:08): under a
  drop's held bass a kick lifts the 30-150 Hz band 0-5 dB (needs 6). `analyze._hits` now also records each hit's
  90-250 Hz attack (rise over the quietest of the 25 ms before) and decay (fall 0.12-0.22 s after); `gl.hit_table`
  counts a hit on the beat with attack >= 15 dB and decay >= 12 as a kick (kick value 0.4 at 15 dB .. 0.9 at 30).
  _CACHE_V 13. New kicks: 17-28 a song, nearly all in drops, never on the snare's beat. Off-beat punches (1:08.7,
  1:09.9 in The Infinite Inside) look the same and are left out: often bass stabs; the owner can say if they are kicks.
  The vocal/synth entrance at 1:11.3 rates as a heavy kick (27 dB out of a gap); the owner: "which is fine".
- 0.1.0.41: the owner, on 0.1.0.40: "a little better but still needs be mostly biased towards the kicks and beats like
  the badge, so it feels weighty". `gl.kick_push` (`u_kick_push`) replaces `busy_kicks`: the badge's camera impulse
  (hits_at zoom) times 0.25 + 0.75 big, added up. Nebula: z = 0.96 t + 2.5 push (flow 80 % of before); in drops a third
  of the travel is kicks, heavy ones up to about 6x the cruise; calm parts move only on real kicks, a quarter as much.
  qa passes on Break The Sky and Gravity Breaks.
- 0.1.0.40 (superseded): Nebula's kick step counts only busy parts (`gl.busy_kicks` -> `u_kick_busy`: each kick weighted by
  energy 0.35..0.6 and a drop over 0.6, not the drop value's fading tail). Calm parts move at the flow alone (speed
  peak 1.6-2.3x its median, was 9-12x); grooves and drops unchanged. qa passes on Gravity Breaks and Break The Sky.
- 0.1.0.39: Leave out in the lyric timing editor (`[out:]` LRC header), Drops clicks choose where to listen
  (double-click/D/Add drop place a drop), and a song's own middle picture for the Default looks (its colours' `badge`).

## Lyric timing by hand (2026-12-10)

- The owner turned down the first editor ("I do not like their plan") and had the art director (Fable) design it:
  `docs/LYRIC_TIMING_PLAN.md` is the design, built as written. `ui/src/views/lyric_timing.rs` (the editor, a second
  view of the Lyrics sheet), `ui/src/player.rs` (the whole song in memory through waveOut; its clock is the
  device's), `stviz/api.py lyrics` (`timing`, `forget_timing`, `timed: "hand"`, `timed_lines` with `check`),
  `stviz/timing.py` (`hand_lrc`, `doubts()`, RULES 3), `stviz/lyrics.py` (`editor_lines`, `checks_of`).
- Doubt marks: the plan's starting rule (`timing.DOUBT_*`). Not tuned against lines known right or wrong: no song has
  exact timed lyrics. On the 16 library songs (timed again under it, 2026-12-10) it marks 0 to 3 lines on 12 of them,
  5 to 7 on Skyward, Unseen and Weightless, and 11 to 17 on Feather Light (of 50), Break The Sky (of 44) and Before We
  Fall (of 37), the three heard worst (57 to 79 %). Hand timings the owner makes are the first ground truth: compare
  `lyrics/<title>.lrc` (hand) with `<title>.before.lrc` (listening) to tune it.
- Screenshots: `WAVEFORM_SHEET=timing` with `WAVEFORM_TIMING_LINE`, `WAVEFORM_TIMING_AT`, `WAVEFORM_TIMING_TAP`.
- `TAP_LEAD_S` (0.06 s taken off each Enter) is an estimate; only the owner's ear can confirm it.
- Audit, three rounds (2026-12-10, the owner: "the lyrics editor is really buggy", seen on another PC, not theirs):
  releases 0.1.0.28 to 0.1.0.30 (CHANGELOG). The editor is driven in tests: `App::for_test()` (main.rs) and
  `lyric_timing.rs` tests `mod drive` run real frames of the view with keys and clicks (no window, no engine);
  `a_session_with_the_sound_device` (ignored: `cargo test session -- --ignored`) plays silence through waveOut.
  Choices left as the plan has them: Enter sets the selected line (not the one being sung), and Space after a pause
  plays from the selected line, not from where it stopped. If the owner finds either confusing, those are the two to
  change (the art director's call).
- Code review (2026-12-11): `docs/LYRIC_TIMING_REVIEW.md` (written by another session, by reading only; not
  committed). 0.1.0.31 fixes its findings except L11 (a Bluetooth headset's delay is not taken off taps: needs the
  owner's ear, or a calibration), A4 (the development switches stay in the shipped app; they do nothing unless set),
  and two small parts: lines pushed later by a line set (rule 4) can still pass the song's end (L14), and a sound
  error keeps waveOut's own words (L17). The test `esc_in_the_paste_box_leaves_the_box_not_the_sheet` fails without
  its fix: egui takes a text box's focus on Esc before the app's code runs, so `App::keys` reads the frame before
  (`was_typing`).
- Code review, round 2 (2026-12-11): `docs/LYRIC_TIMING_REVIEW_2.md` (another session, by reading; not committed,
  excluded like round 1). Every finding was checked against the code and found real. 0.1.0.34 fixes all but N10 (each
  visit to a song cuts its whole sound again: caching would keep 50 to 350 MB a song on disk for a few seconds saved)
  and B4 (`WAVEFORM_DEV` turns the update check off: a development switch nobody sets). Notable choices: N1, Save with
  new words carries a timing by hand over (`timing.carry_times`: a kept line keeps its times, a corrected one its
  start); N7, Undo back to a timing that was not by hand sends `forget_timing` (`Save::Forget` in the editor); N2,
  `%LOCALAPPDATA%\WaveForm\lyrics-not-saved\<hash>.json` holds a timing whose save failed until one gets through, sent
  again after the first song list of a run (not in a screenshot run).
- Videos made again (2026-12-11, the owner: "instead of overwriting it needs to append the new look to the name if an
  existing already exists"): `__main__._video_name` gives `Song (<look title>).mp4`, then `(<title> 2)`, when
  `Song.mp4` is there; the engine says the name in its `look` event (`out`). `done`, the song list's `video` and its look are still those of
  `Song.mp4`. Tested in `tests/api_test.py` (three renders of one song).
- Screenshots need songs: the dev folder's songs folder is empty (they moved to `D:\Music\Music\Static Trapeze`); a
  scratch engine folder with its own `user.json` pointing there works (copy `stviz`, `config.toml`, `palettes.json`,
  the exe; junctions for `shaders`, `assets`, `.venv`).

## Lyrics and weighted kicks (2026-12-09)

- Lyrics on the Default looks (`stviz/lyrics.py` draws them, `stviz/text.py` sets the type, `shaders/post/composite.glsl`
  composites them). The owner picked three styles from draft videos: karaoke, rise, cinema (halo was dropped);
  then asked for highlight (karaoke without the fill: the whole line lights up) and for cinema in normal case.
  Settings > Lyrics > Make room (look.lyrics_room, on by default): the figure moves up for the lyrics.
- Where they come from: the song file's lyrics tag, or `lyrics/<title>.txt` (pasted in the app); timed lyrics are
  `lyrics/<title>.lrc` (enhanced LRC, word times; `lyrics._words` also reads a time after each word, syllable times,
  `[mm:ss]` in the line and an untimed first word, 0.1.0.66). A line
  wrapped on two rows fills (karaoke) and rises (rise) row by row: `_Pic.split`/`n0`, `u_lm.z`.
  Section labels (`timing._SECTION`) are a line in [ ] that starts with a label word, or the word with only a number,
  a repeat or another label word after it (bare, in ( ) or quotes), or a line that starts with one and ends with a colon.
  Until 0.1.0.67 any line that started with one was dropped ("Break the silence" never reached the timing).
  A timing that lacks written lines shows them untimed in the editor (`api.lyrics`, `timing.times_lines`,
  `carry_times`); a render times such an automatic timing again (`timing._times_written`).
  `stviz/timing.py` times written lyrics by listening: faster-whisper
  (Whisper large-v3 turbo, int8 on the CPU, about 2 minutes a song) hears the words, a global alignment matches them
  to the written ones, and lines it misheard are placed again by forced alignment with the timed words either side.
  The owner: it is only for lyrics that are in the file or given ("its only really meant if the lyrics are already
  included in the file or manually provided"); WaveForm never writes lyrics itself.
- The model and its packages are not in the installer: `timing.fetch` downloads them on request (pinned, SHA-256 checked)
  to `%LOCALAPPDATA%\WaveForm\speech`. A render times a song's lyrics before its frames (`__main__.run`, event
  `lyrics`). The app: the Lyrics sheet (`ui/src/views/lyrics.rs`), Settings > Lyrics, `stviz.api lyrics` and `speech`.
- Unstoppable's lyrics (from the owner's prompt file for the song) were written into its FLAC (the owner's music
  library) and its MP4 in the songs folder as a lyrics tag, with the owner's yes, streams copied, dates kept; the
  untagged originals are in `private\originals` (git-ignored).
- Camera zoom on kicks follows each kick's weight (`gl.hit_table` column `zoom`: the low end's jump against the song's
  heavy kicks); snares, claps and stabs no longer zoom. The owner: "lighter beats shouldn't have the same weight as
  heavier beats on the same song".

Read this section first, then `CLAUDE.md` (the rules), `docs/WORKING_WITH_THE_OWNER.md` (how the owner works and
what they like, in their words) and, for any work on the visuals, `docs/ART_DIRECTION.md` (the brief: it wins over
`PLAN.md`, `docs/SCENES.md` and the history below). The app is planned in `docs/UI_PLAN.md`.

The agent that built all of this was closed down after this session. The owner's words: "once you are done and
everything is fixed I'm going to close you down and start using the Opus as my main agent in the
D:\Stuff\DevFolder\WaveForm folder as the new project folder." You are that agent, and this folder is the project.

## What this is

A renderer for the owner's YouTube music channel, StaticTrapeze: 38 songs, each becomes a 1440p60 video of a
"world" built round its album cover and driven by the music (GLSL fragment shaders rendered with moderngl, encoded
with ffmpeg, everything decided offline from an analysis of the song). `Make Videos.bat` / `python -m stviz` is the
runner; `python -m stviz.api` is the same engine for a program to drive.

## Where things stand

**The owner has stopped all rendering** ("stop all generation", 2026-12-08 evening) and has not seen any of the
round 4 changes below. Nothing was rendered after them except test stills. **Do not start a render until they ask.**
When they do, they give the command in words ("regen the default for Velvet", "go ahead"); the commands are under
"Rendering for the owner".

Round 4 is the owner's list after watching one song (Velvet Eclipse) in full in every visual. It is in
`docs/ART_DIRECTION.md` section 1 word for word; what was done about each line is in section 7 there. In short:

| The owner asked | Done |
|---|---|
| Camera zoom on normal kicks 35 % less | `gl.HOUSE["punch"]` 0.019 -> 0.0124 |
| Kick brightness 25 % less in every look but the default | `gl.KICK_LIGHT = 0.75` scales `u_kick`, bloom pump and fringe; scene meta `"kick_light"` overrides (the default looks say 1.0). Measured 75 to 77 % of before in all 14 worlds |
| "Detection for normal kicks seems off in places" | It was: a new reading of the drum hits for the picture (`analyze._hits`). Drop finding still uses the old one (`_drums`), so no confirmed drop moved (score unchanged: 75 of 78) |
| ridgeline -> "default_v2", ridgeline kept as legacy | `default_v2.glsl` (the default with the spikes ring); ridgeline has role `legacy`; its three songs now have default_v2 |
| A "very very nice" round visualizer in the classic style, "candidate for a default_v3" | `default_v3.glsl` |
| eclipse, skyline: drop ring softer and slower, like clouds | scene meta `"ring_soft": 0.75` (new), lower `shock` |
| skyline: water a quarter of the frame, the ring's spikes in the reflection | done; worlds can now mirror the ring layer (`u_ring`, `ring_light()`) |
| ocean: circle_spikes with its reflection; the ring over the water like a shockwave | done |
| mandala: flower effects, not streaks and a ring | petals flutter on kicks; a drop opens a corolla of petal outlines |
| aurora: slower, more light detail, no hard edges, far more landscape, cover 15 % fainter | done |
| spiky blob: accurate detailed reflections, livelier in quiet parts, art in the surface, muted spikes through it | done (reflections are traced a second time) |
| A UI plan, Rust, with options like turning off drop detection | `docs/UI_PLAN.md`; the engine side is built and tested: `stviz/api.py`, `stviz/config.py`, `[timing] drops`, `[react]` |

Checks at the end of round 4: `python -m stviz.analyze --selftest`, `tests\acceptance.py` (ALL PASSED),
`tests\api_test.py` (API OK), `tools\drop_score.py` (75 of 78 main drops, as before), and a whole-song flash
measurement of every changed look on Velvet Eclipse (`preview qa`: none over 2.0 flashes a second, the limit is
3; the table is in `docs/ART_DIRECTION.md` section 7.4).

**Videos.** The folder this project was built in, `%USERPROFILE%\Videos\StaticTrapeze Visualizer`, still holds
25 finished videos in `output\` (13 GB). They were made before round 4 and are out of date; they were left there
and are not in this folder. `output\` here holds only the 38 sidecars (`*.look.json`), so every song keeps its
world, ring and seed when it is rendered. The owner's review copies are in `D:\Shared`
(`Velvet Eclipse - NN name.mp4`, all 15, and `Unseen (Halloween Edition) - 01..09`), also from before round 4.

## What comes next, in the owner's order of interest

1. **The app** (`docs/UI_PLAN.md`): what they started you for.
2. **When they ask**: the review renders of round 4, then the full batch (below).
3. Open questions they have not answered (ask once, when it fits, not as a list):
   - (Settled by measurement, no answer needed: `cubes` flashed 3.5 times a second on Velvet Eclipse before round
     4, over the limit of 3. After round 4 it measures 2.0, and every other changed look 1.0.)
   - The default look's backdrop is the cover itself, so lettering painted on a cover shows. Does that bother them?
   - Who or what emptied `output\` during a render on 2026-12-08 (videos and sidecars gone, recycle bin empty)?
     The renderer deletes nothing. Every look is also kept in `looks.json` since then.
   - The covers are 560 to 1024 px video frames. Original cover files would sharpen every world that shows them large.
   - default_v2 and default_v3 are candidates: which becomes "default" is theirs to say (`[look] default`).

## Rendering for the owner

They review whole videos on their phone from `D:\Shared`. Their words: "no just do full renders from
now on", "no more sends", "Move finished velvet ones to d phone backups shared as they finish". So: full songs at
full quality, moved there as each finishes, and a line of text saying what is there. No clips, no reels, no files
sent to them.

```powershell
$env:PYTHONPATH = (Get-Location).Path
# one song in every visual (the review set they use): output\all visuals\<song>\NN name.mp4, about 5 min each
.\.venv\Scripts\python.exe tools\all_visuals.py "Velvet Eclipse"
.\.venv\Scripts\python.exe tools\all_visuals.py "Velvet Eclipse" emblem,ocean      # only these; numbers and seeds stay
# all 38 with their saved looks, about 3 hours
.\.venv\Scripts\python.exe -m stviz --all --keep-look
.\.venv\Scripts\python.exe tools\verify_batch.py output "$env:USERPROFILE\Videos\StaticTrapeze Youtube" previews\output_contact_sheet.jpg
```

A visual keeps its number in `all_visuals.py` (01 default ... 15 skyline, 16 default_v2, 17 default_v3; 13 was
ridgeline), so a new file replaces the old one in the shared folder. Copy as `<song> - NN name.mp4`.

While a render runs: edit no existing shader and add no scene whose name does not start with `_` (the renderer
reads the shaders and every scene's meta again for each song). A render that is stopped leaves a folder, `Song.part`, that the next
render of the song goes on from.

## How it fits together

- **One world per song, built round the album cover.** A scene is one file, `shaders/scenes/<id>.glsl`, with its
  settings as JSON in a leading `/* meta {...} */`. Roles: `main` (picked for songs by mood), `drop`, `circle` (the
  ring styles, `circle_*.glsl`), `optin` (Default's versions: `emblem` = "default", `default_v2`, `default_v3`;
  their badge is WaveForm's `assets/badge.png` or the picture chosen in Settings (`[look] badge`); only when asked
  for), `pick` (by hand only: new worlds, and looks of the badge's own such as Glasswing and Cymatics), `legacy`
  (retired, kept, only by name: `ridgeline`). A name starting with `_` is hidden.
- **Analysis** (`stviz/analyze.py`): per-frame levels, the spectrum history, the drum hits for the picture
  (`_hits`), the drops (`_drops_from`, on the beat grid; main ones get the ring, soft ones the flash only). All 38
  songs' drops are pinned in `config.toml [drops]` from the owner's ear; that list is also the answer key for the
  finder (`tools\drop_score.py`). Bump `preview._CACHE_V` whenever the analysis changes what it computes.
- **Engine** (`stviz/gl.py`): draws the ring layer, then the world (which may mirror the ring: `u_ring`), blooms,
  grades, lays the cover in at `u_disc`, adds the title. `HOUSE` holds the house reactions; `[react]` in the
  settings multiplies them. One number says how big a moment is (`u_big`); every kick reaction is times it.
- **Looks** (`stviz/looks.py`): which world, ring, colours and seed a song gets; saved beside each video
  (`.look.json`) and in `looks.json`. `--keep-look` renders a song again exactly as it was.
- **Settings**: `config.toml` (by hand, commented) <- `user.json` (written by the app through `stviz.api`) <- a
  job's own overrides. `stviz/config.py` is the only reader.
- **Preview tool** (`python -m stviz.preview`): stills, strips, review sheets, clips, whole-song flash numbers.
  It is how every picture in this project was judged before a render.

## Looks (the sidecars, 2026-12-08)

| song | energy | bright | world + ring | video in the old folder |
|---|---|---|---|---|
| A Little While | 0.09 | 0.76 | bokeh + none | yes |
| A World Awakening | 0.52 | 0.19 | eclipse + none | yes |
| Above the Clouds | 0.43 | 0.99 | clouds + bars | yes |
| Aetheria | 0.94 | 0.45 | gridrun + none | yes |
| Aetheric Horizon | 0.99 | 0.46 | blob + none | yes |
| Aurora Pulse | 0.41 | 0.27 | cubes + none | yes |
| Before We Fall | 0.09 | 0.95 | ocean + none | yes |
| Beyond Gravity | 0.83 | 0.37 | default_v2 + spikes | yes |
| Break The Sky | 0.64 | 0.84 | skyline + dots | yes |
| Cosmic | 0.87 | 0.44 | gridrun + bars | yes |
| Deep Territory | 0.43 | 0.28 | saturn + none | yes |
| Feather Light | 0.80 | 0.04 | blob + none | yes |
| First Light | 0.53 | 0.34 | orbit + none | yes |
| Fragments of Forever | 0.08 | 0.09 | bokeh + none | yes |
| Gold to Silver | 0.23 | 0.38 | aurora + none | yes |
| Gravity Breaks | 0.36 | 0.21 | nebula + none | yes |
| High Altitude | 0.47 | 0.32 | saturn + none | yes |
| Horizon Bloom | 0.65 | 0.44 | default_v2 + spikes | yes |
| Low Orbit | 0.01 | 0.07 | ocean + none | yes |
| Nova Horizon | 0.49 | 0.21 | eclipse + none | yes |
| Sea of Glass | 0.08 | 0.71 | bokeh + none | yes |
| Shadow & Light | 0.36 | 0.15 | orbit + none | yes |
| Skyward | 0.85 | 0.48 | gridrun + dots | yes |
| Subharmonic Horizon | 0.22 | 0.99 | clouds + bars | yes |
| The Infinite Inside | 0.22 | 0.50 | aurora + none | yes |
| Tidal Ascent | 0.10 | 0.41 | ocean + none | no |
| Unanswered | 0.59 | 0.98 | mandala + none | no |
| Unbroken | 0.80 | 0.29 | cubes + none | no |
| Undertow | 0.24 | 0.29 | nebula + none | no |
| Unseen (Halloween Edition) | 0.41 | 0.64 | mandala + none | no |
| Unseen | 0.43 | 0.68 | clouds + spikes | no |
| Unspoken | 0.40 | 0.23 | saturn + none | no |
| Unstoppable | 0.96 | 0.97 | gridrun + dots | no |
| Unwavering | 0.51 | 0.64 | mandala + none | no |
| Valkyrie Ascent | 0.15 | 0.39 | aurora + none | no |
| Velvet Eclipse | 0.92 | 0.20 | blob + none | no |
| Weightless | 0.68 | 0.91 | skyline + dots | no |
| Where the Sky Breaks | 0.60 | 0.42 | default_v2 + spikes | no |

A saved ring that a world no longer lists is picked again at render time (ocean now has `spikes`, skyline `dots`
or `spikes`). `tools\replan_looks.py` would re-plan all 38 from the mood map and undo the hand placements.

## Commands

```powershell
$env:PYTHONPATH = (Get-Location).Path
.\.venv\Scripts\python.exe -m stviz.analyze --selftest
.\.venv\Scripts\python.exe tests\acceptance.py
.\.venv\Scripts\python.exe tests\api_test.py
.\.venv\Scripts\python.exe tools\drop_score.py                      # after any change to drops, beat grid or _drums
.\.venv\Scripts\python.exe -m stviz.api info
.\.venv\Scripts\python.exe -m stviz.preview still ocean --song "Velvet Eclipse" --at drop --out x.png
.\.venv\Scripts\python.exe -m stviz.preview strip mandala --song "Velvet Eclipse" --at 52.6 --step 0.12 --n 8 --out x.png
.\.venv\Scripts\python.exe -m stviz.preview qa --scenes cubes,eclipse --song "Velvet Eclipse" --where 3
.\.venv\Scripts\python.exe -m stviz --songs "Sea of Glass" --quality draft --keep-look
```

Run them from PowerShell: python started from Git Bash does not find ffmpeg, and bare `python` in Git Bash is the
Windows Store stub and hangs. The interpreter is always `.\.venv\Scripts\python.exe`.

---

# History

Everything below is older and partly superseded. The first block is the handoff of round 3 (2026-12-08, afternoon).

## Round 3 handoff (superseded by the section above)

### State then

- **14 world scenes** (`shaders/scenes/*.glsl`): aurora, blob, bokeh, clouds, cubes, eclipse,
  gridrun, mandala, nebula, ocean, orbit, ridgeline, saturn, skyline. Retired scenes are
  `_*.glsl` (never picked): round 3 retired vinyl, stage, ferris and abyss on the owner's word.
- **Round 3 changes** (2026-12-08, all on the owner's notes; `docs/ART_DIRECTION.md` section 1):
  - The cover is no longer a disc with a ring in every world. Disc worlds keep it where it is the
    world's round body. Six worlds carry it in their own picture and have no disc at all (meta
    `"cover": "world"`, alpha 0 everywhere): cubes (the sky), aurora (behind the curtains), bokeh
    (a readable backdrop), nebula (through an opening in the gas), orbit (the surface of the
    world), blob (painted on the front of the ball). Ocean has a plain moon with a glow, no ring.
  - bokeh is free bubbles again (the music is in the bubbles), mandala is a flower of filled
    petals whose lengths are the spectrum, nebula shows the music as light echoes running out
    from the cover (plus shafts, flaring stars, star dust and a shockwave on the drop), clouds
    has a wavy blanket shaped by the spectrum and lit by the sun (the horizon towers are scenery
    now, the swell slow and smooth; the bank on the horizon is a marched volume of cumulus, not
    rows of puffs), ocean looks from above its swell, which shrinks away from the bottom of the
    frame into a calm far sea and a misty horizon, and its water has wind ripples and glints;
    skyline stands on a strip of floor along the bottom of the frame; saturn's near rings pass
    in front of the globe;
    orbit has a thin atmosphere with two hair lines riding on the spectrum, blob has the cover
    painted on the front of the liquid in the old sticker's place (not behind a window, and not
    wrapped over the whole ball: the owner rejected both), eclipse has a black border round the
    artwork.
  - `cover.enlarge` brings every cover to 2560 px with firm edges for `Engine.set_art` (the
    covers are 560 to 1024 px video frames; original files would be better still).
  - **The song's clock**: every world has its own small progress marker, each drawn differently
    (`progress()` in `common.glsl`; `docs/ART_DIRECTION.md` section 4b). No shared marker.
  - **How hard a kick hits** is one number, `u_big` = `gl.hit_gain(energy, drop)` times
    `gl.song_gain(mood)` (`Engine.song`, set by the pipeline and by `preview.dress`). It scales
    the camera punch, bloom pump, lens fringe and disc pulse in the engine and every kick ring or
    flare in the shaders (`docs/ART_DIRECTION.md` section 4c).
  - **Drum hits**: the analysis finds every drum hit, kick or snare (`analyze._drums`,
    `Features.hits`: frame, strength against the song's own hard hits, punch). The engine builds
    `u_kick` from them (`Engine.scalars`, `gl.hit_table`, `gl.hits_at`) and hands the shaders the
    live rings as `u_hits[8]`. There is one big ring per drop, on the kick the drop starts on
    (`hit_rings(x)` in `common.glsl`; the ring layer, mandala, orbit, ridgeline, skyline and
    saturn draw it); every other hit is brightness (a glow round the disc, bloom, each world's
    flares). The analysis' own `kick` (low band only) still feeds the mood measure and the look
    picker, nothing else.
  - **Drops start on their hit** (`analyze._drops_from`, see `docs/ART_DIRECTION.md` 4c): every song has a fixed
    tempo and a drop is the first hard hit ON THE BEAT (`_beat_grid`) where the sub-bass comes in after a breath.
    The energy curve's section edge only says where to look. Drops are main (one big ring: `Features.rings`,
    `gl.ring_drops`) or soft (a pre-drop, a return after a short break, a step up: flash only).
    **All 38 songs are pinned** in `config.toml [drops]` from the owner's verdicts (`73.4` main, `"113.0 soft"`).
    Check with `python tools\drop_reel.py ["Song,Song"]` -> `previews/review/drop_check_N.mp4` (running clock in
    tenths, yellow on the drop's frame) and `previews/review/drop_check.md` (the sheet the owner fills in); correct
    in the config and re-render that song alone (`python -m stviz --songs "Song" --keep-look`).
    `python tools\drop_score.py` analyses every song WITHOUT its list and scores the finder against it (75 of 78
    main drops, 74 with the ring, 2026-12-08): run it after any change to the drop finder, the beat grid or the drum hits.
  - `tools\drop_reel.py` joins its pieces with the concat filter: eight songs are 44.1 kHz, thirty 48 kHz, and the
    concat demuxer played the 44.1 kHz ones 9 % fast (their drops sounded early). Measured after the fix: within
    0.04 s.
  - New per-frame value `loud` (`u_loud`): how loud the music sounds against the song's average, 1 = average
    (`analyze._loudness`). The eclipse's corona follows it.
  - **Calm songs are drawn smooth**: `gl.song_soft(mood)` -> `Engine.soft` -> `u_soft`. Their
    hits swell instead of snapping, their rings are slow and broad, and `spec()` / `specAt()`
    read the spectrum a little averaged. The spectrum history is mipmapped for this
    (`specSoft(band, age, lod)`; clouds and ocean use it for their swell).
  - The preview caches each song's analysis on disk; `preview._CACHE_V` (now 8) must be bumped
    whenever `analyze.py` changes what it computes, or previews show the old analysis.
  - New helpers in `common.glsl`: `art_soft`, `art_level`, `art_gain`, `art_cap`, `art_mean`,
    `progress`, `hit_rings`, `specSoft`; new uniforms `u_big`, `u_soft`, `u_hits`.
  - `tests\acceptance.py` knows both kinds of world and prints ALL PASSED. `preview qa` on
    "Break The Sky": every scene at most 2 flashes per second (limit 3).
- **Looks**: the table below is what the sidecars (`output/*.look.json`) hold. Songs of retired
  scenes were placed by hand. `config.toml [look.pin]` pins Aurora Pulse to cubes and Before We
  Fall to ocean (its cover is two flat pale fields and cannot be a ghost).
- **Videos**: see "Render status" at the end of this section.
- Review material: `previews/review/round3/` (mock sheets and 16 s clips sent to the owner),
  `previews/review/batch_*.jpg` and `all_38_drop.jpg` (from the rendered videos,
  `tools\batch_sheet.py`), phone clips in `previews/clips/` (`tools\phone_clips.py ["Song,Song"]`).
- To re-render songs with their saved look (a full batch takes about 2.7 hours):

  ```powershell
  .\.venv\Scripts\python.exe -m stviz --songs "Unseen,Low Orbit" --keep-look
  .\.venv\Scripts\python.exe -m stviz --all --keep-look
  .\.venv\Scripts\python.exe tools\verify_batch.py output "$env:USERPROFILE\Videos\StaticTrapeze Youtube" previews\output_contact_sheet.jpg
  ```

### How it fitted together

- **One world per song, built around the album cover.** Each world's meta has `mood`
  (energy, brightness), `disc` (centre and radius of the cover in the frame), `rings` (ring styles
  it accepts, `none` = disc and rim only), `ring_fx` (shade, rays, dust, shock, rim, reach,
  pulse), `affinity`, and optionally `"cover": "world"`. Details for authors: `docs/SCENES.md`
  section 1b and `docs/ART_DIRECTION.md` section 3.
- **Engine** (`stviz/gl.py`): the world renders; the ring layer (`circle_<style>.glsl`) renders
  around `u_disc`; the world's alpha is disc visibility and masks ring and cover (bloom pass and
  composite); the cover sprite (`cover.sprite`) is laid in after the grade at `u_disc`, following
  the pulse (`gl.disc_radius`, the only copy of the formula) and the kick zoom, with 0.3 of the
  bloom screened over it. `u_art` holds the cover's centre square, mipmapped: disc worlds reflect
  it with `disc_art`, "cover": "world" scenes paint it with `art_soft`.
  The engine still runs the (invisible) ring pass for "cover": "world" scenes; skipping it would
  save a few percent of render time and is the one open piece of plumbing.
- **Colours** come from the cover (`cover.palette`, `[look] palette_source = "cover"`).
- **Picker** (`stviz/looks.py`, mood from `stviz/mood.py`): nearest scene on the mood map, scenes
  of the last 3 songs at 0.3 weight and of the 3 before at 0.6; ring from the world's list by
  energy, the last two stepping aside. `[look.pin]` pins songs. Title pairing is off
  (`title_pairing = true` or `--pair-titles` turns it on). `circle = false` gives every song
  ring `none`.
- **Keep-look** (`looks.keep`): scene and seed stay; a retired scene, a pin elsewhere, or a ring
  the world no longer lists is picked again.

### Looks then

| song | energy | bright | scene + ring |
|---|---|---|---|
| A Little While | 0.09 | 0.76 | bokeh + none |
| A World Awakening | 0.53 | 0.19 | eclipse + none |
| Above the Clouds | 0.42 | 0.99 | clouds + bars |
| Aetheria | 0.99 | 0.45 | gridrun + none |
| Aetheric Horizon | 0.99 | 0.46 | blob + none |
| Aurora Pulse | 0.41 | 0.27 | cubes + none |
| Before We Fall | 0.10 | 0.95 | ocean + none |
| Beyond Gravity | 0.72 | 0.37 | ridgeline + spikes |
| Break The Sky | 0.64 | 0.84 | skyline + dots |
| Cosmic | 0.87 | 0.44 | gridrun + bars |
| Deep Territory | 0.43 | 0.28 | saturn + none |
| Feather Light | 0.80 | 0.04 | blob + none |
| First Light | 0.53 | 0.34 | orbit + none |
| Fragments of Forever | 0.08 | 0.09 | bokeh + none |
| Gold to Silver | 0.36 | 0.38 | nebula + none |
| Gravity Breaks | 0.36 | 0.21 | orbit + none |
| High Altitude | 0.45 | 0.32 | ridgeline + spikes |
| Horizon Bloom | 0.66 | 0.44 | cubes + none |
| Low Orbit | 0.01 | 0.07 | ocean + none |
| Nova Horizon | 0.59 | 0.21 | eclipse + none |
| Sea of Glass | 0.13 | 0.71 | bokeh + none |
| Shadow & Light | 0.36 | 0.15 | nebula + none |
| Skyward | 0.85 | 0.48 | skyline + none |
| Subharmonic Horizon | 0.23 | 0.99 | clouds + bars |
| The Infinite Inside | 0.22 | 0.50 | aurora + none |
| Tidal Ascent | 0.10 | 0.41 | ocean + none |
| Unanswered | 0.59 | 0.98 | mandala + none |
| Unbroken | 0.80 | 0.29 | cubes + none |
| Undertow | 0.24 | 0.29 | nebula + none |
| Unseen (Halloween Edition) | 0.41 | 0.64 | mandala + none |
| Unseen | 0.43 | 0.68 | clouds + spikes |
| Unspoken | 0.40 | 0.23 | saturn + none |
| Unstoppable | 0.96 | 0.97 | gridrun + dots |
| Unwavering | 0.51 | 0.64 | mandala + none |
| Valkyrie Ascent | 0.15 | 0.39 | aurora + none |
| Velvet Eclipse | 0.92 | 0.20 | blob + none |
| Weightless | 0.68 | 0.91 | skyline + dots |
| Where the Sky Breaks | 0.60 | 0.42 | ridgeline + spikes |

Every scene two or three times, never twice in a row. `tools\replan_looks.py` would re-plan all
38 from the mood map and undo the hand placements: pin what must stay first.

### Commands then

```powershell
$env:PYTHONPATH = (Get-Location).Path
.\.venv\Scripts\python.exe tests\acceptance.py
.\.venv\Scripts\python.exe -m stviz --songs "Sea of Glass" --quality draft --keep-look
.\.venv\Scripts\python.exe -m stviz.preview still bokeh --song "Sea of Glass" --at drop --out x.jpg
.\.venv\Scripts\python.exe -m stviz.preview clip mandala --song "Unanswered" --start 52 --dur 16 --res 1280x720 --crf 23 --out x.mp4
.\.venv\Scripts\python.exe -m stviz.preview qa --song "Break The Sky" --where 3
.\.venv\Scripts\python.exe -m stviz.preview bench
```

### Render status then

**2026-12-08, evening: the full render of all 38 was RESTARTED** (`python -m stviz --all --keep-look`; log
`%TEMP%\stviz_r5\render_all.log`), because the owner updated the cover art of some songs in the songs folder and
asked for gridrun's sun to be smaller. The first run was stopped at song 14.

- Drops: the owner's confirmed list (`config.toml [drops]`, third check's sheet). Detector: 75 of 78 main drops
  unpinned (`python tools\drop_score.py`).
- Looks: every sidecar in `output/` holds the planned look. `output/` lost its files once during a render
  (cause not found); the 31 lost sidecars were rebuilt from the table above (seed made from the title, original
  seeds lost), and A World Awakening, Aetheria, Aetheric Horizon and Beyond Gravity got their earlier looks back
  from `previews/render_batch.log`. Every finished song is also kept in `looks.json`.
- gridrun: the sun is 1.24x the disc (was 1.75x), a striped border round the cover.
- The channel look is `shaders/scenes/emblem.glsl` (renamed, acceptance test 5b added; ALL PASSED before the
  restart). Default colours: the cover's (`[look] emblem_colors = "cover"`); its backdrop is the cover itself,
  slightly soft, at 0.95x with a wide soft border.
- `python -m stviz` with no parameters is now the simple runner (four questions); parameters are for automation.

After it: `tools\verify_batch.py`, the sheets (`tools\batch_sheet.py`), the phone clips (`tools\phone_clips.py`),
and a report to the owner. **While a render runs: touch no existing shader and add no scene without a leading
underscore** (it reads the shaders and every scene's meta again for each song).

When everything above is done, the command for a later full render is still:

```powershell
.\.venv\Scripts\python.exe -m stviz --all --keep-look      # about 3 hours
.\.venv\Scripts\python.exe tools\verify_batch.py output "$env:USERPROFILE\Videos\StaticTrapeze Youtube" previews\output_contact_sheet.jpg
```

Open after the render:
- The covers are 560 to 1024 px video frames. Original cover files, if the owner has them, would sharpen orbit and
  the spiky ball more than `cover.enlarge` can.

---



## Round 2 (2026-12-07/08), in short

Disc system and 18 worlds; all 38 videos rendered once (21.3 GiB) and verified; clouds, ocean and
vinyl were corrected after review and their six songs re-rendered. Round 3 replaced that batch.
## Implementation session (earlier)

- `stviz/looks.py`, `overlay.py`, `pipeline.py` moved in from `reference/` (unchanged logic;
  `looks` now says which config list is wrong when a whitelist leaves nothing to pick, and
  `pipeline` explains a failed overwrite of a video that is open in a player).
  `reference/` removed.
- `stviz/__main__.py` written: menu (two columns for 38 songs), CLI flags, pre-flight checks,
  skip / re-render / keep-look prompt, disk estimate, progress bar, error log, keep-awake,
  Ctrl+C cleanup, summary, flash warning per song.
- `encode.py`: ffmpeg runs in its own process group (Ctrl+C handling, see PLAN.md section 2).
- `tests\acceptance.py`: **ALL PASSED**.
- Verified by running it: menu via `Make Videos.bat`; two songs at `draft` through the menu
  (different scene and palette each, title card, drop scene, fades, BT.709 tags, sidecar);
  skip prompt; keep-look reuses the saved look; typo in `--songs` suggests the right title;
  unknown quality is explained; bad menu input re-prompts; an interrupt mid-render leaves no
  `.part` file and no ffmpeg process. Test renders were deleted afterwards.
- `output/Aurora Pulse.mp4`: one real upload-quality video rendered through the finished tool
  (1440p60, 765 MB, 2:56 to render; details in `PLAN.md` section 7). `state.json` holds the
  shuffle bags after that one pick.

What is left is the user's: watch the showreel and samples, and upload one video unlisted to
confirm YouTube processes it to 1440p60.

## User review, circle layer, one scene per song (latest)

The user watched the batch and rated the scenes (not how well they fit each song, which they
called less important):

| verdict | scenes |
|---|---|
| Good | cubes (buildings), mandala (flower), eclipse, gridrun, blob (spiky ball), ridgeline, skyline, and halo's circle |
| Good idea, needs more audio | orbit (atmosphere), ocean, clouds, aurora |
| Bad | tunnel, kifs, scope, smoke, bokeh, ink |
| No verdict | nebula, ribbons |

Other feedback:

- Pairs (main scene plus drop scene) do not work: they liked both halves of some pairs, but not
  together.
- The album art needs a spot: the floating rectangle card looked out of place.
- The colours should match the art.

What changed:

- **Retired scenes:** the 6 bad scenes were renamed to start with `_`, plus `_halo`, so none of
  them is ever picked. This also removed every scene that tripped the flash check (kifs, tunnel).
- **No pairs by luck:** `drop_scene_chance = 0`. Keep-look re-renders also drop the drop scene while the
  chance is 0.
- **Circle layer:**
  - `shaders/scenes/circle_{bars,wave,dots,scope,spikes}.glsl`, role `"circle"`, are drawn over
    the main scene in HDR.
  - Their rgb is added light, and their alpha hides the background (premultiplied). This happens
    in `down.glsl` (first pass) and `composite.glsl`.
  - What all styles share is in `common.glsl` `circle_*`: rays, rims, kick and impact rings,
    dust, a shade behind the ring, and the opaque disc.
  - `cover.disc` lays the cover's centre square into the disc after the grade.
  - The disc grows with `gl.circle_pulse`, which must match `circle_radius()` in GLSL.
- **Looks:** `Look.circle` comes from its own shuffle bag (`looks.pick_circle`), is recorded in the
  sidecar, and is added on keep-look when missing.
- **Config:** `[look] circle = true`. `cover_card` and `center_image` are gone, and so is the
  rectangle card.
- **orbit:** the airglow line and the glow under it follow the spectrum along the limb.
- **circle_wave:** toned down, because the pale top palette stops washed it out.
- **Tests:** **ALL PASSED**, including new checks for the circle layer and for "no pairs".
- **Preview:** `previews/circle_preview.jpg` shows all 13 scenes with a circle, cover and cover
  colours (sent to the user).
- **Batch:** all 38 songs are being re-rendered with `--all --keep-look`.
  - Songs whose old main scene is still in use keep it. Retired ones get a new pick from a fresh
    bag (`state.json` was reset).
  - Cosmic was set to blob by hand ("spiky ball good").
- **Not done:** ocean, clouds and aurora have no extra waveform of their own. The circle now gives
  them one in the middle of the frame. Revisit if the user still wants more.

## Album cover card and cover colours (superseded by the section above)

User feedback on Aurora Pulse: they did not like the liquid main scene (`ink`), liked the
buildings (`cubes`), and missed the album cover. They also asked for more colour variety, or
colours that match the album art.

- `stviz/cover.py`:
  - `load` gets the song file's first video frame, which is the cover baked in by the old
    pipeline, and cuts off its letterbox bars.
  - `card` draws the cover centred, 36 % of the width or 42 % of the height at most, with rounded
    corners and a soft shadow.
  - `palette` builds 5 colours from the cover. The hues come from the cover. Lightness and chroma
    per stop are the medians of the 16 hand-made palettes, so brightness and flashing behave as
    before.
- `gl.Engine.set_cover` and `composite.glsl`: the card is drawn after the grade and under the
  title, and it zooms with the kick punch.
- `config.toml [look]`:
  - `cover_card = true`.
  - `palette_source = "cover"`, or `"random"` for the old palette bag. Look palette `"cover"` means
    the colours come from the cover, and the sidecar records the hex values under `colors`.
  - Keep-look re-renders switch to the cover colours when `palette_source = "cover"`.
- Tests: new section 4b. **ALL PASSED**.
- `output/Aurora Pulse.mp4` was re-rendered as `cubes` only, with cover colours and seed 0.9734:
  1230 MB, flash 1.5/s, no warning. The other 37 videos are still the old style, with no card and
  named palettes.
- Not checked yet: how the card sits over scenes with a hero in the middle (halo, mandala,
  eclipse, kifs, blob, tunnel). Halo also draws the emblem in its centre slot, under the card.
  Review a contact sheet of all 20 scenes with the card before re-rendering everything.

## Batch run (2026-12-07)

- All 38 songs are rendered at `high` in `output/`: 37 in 2:03:05, plus Aurora Pulse earlier. That is
  20.6 GiB and 111 minutes of video, with no failures.
- Every file was checked:
  - 2560x1440 at 60/1, H.264, yuv420p, with BT.709 tags.
  - AAC audio, and the moov atom placed before the media data (faststart).
  - Video and audio streams the same length.
  - `.look.json` present.
- `previews/output_contact_sheet.jpg` shows one frame per video, with the drop scene as an inset.
- Open findings:
  - **Flashing over the limit in 9 videos** (`flash_over_s` in their `.look.json`).
    - The serious ones all use `kifs`, as main or drop scene: Nova Horizon 7.6 s, A World Awakening 4.2 s,
      Gold to Silver 3.9 s (at 5/s), Tidal Ascent 1.9 s and Skyward 1.8 s.
    - The marginal ones run at 3.5/s for 0.1 to 0.3 s: Beyond Gravity, Shadow & Light, Unanswered and
      Break The Sky. Most of them use `tunnel`.
    - Both scenes passed the scene QA on Break The Sky, so testing a scene on a single song with one
      palette and seed is not enough.
  - **Look-alike pairs.**
    - The scene bag and the palette bag are drawn independently, so the same scene and palette can come
      back together in a later cycle.
    - Before We Fall and Valkyrie Ascent are both gridrun + mandala in vapor. Aetheric Horizon and
      Shadow & Light are both eclipse in sunset.
  - **Proposed fix:**
    1. Calm `kifs` at the source, and `tunnel` a little.
    2. Make the picker skip a scene and palette pair that has already been used.
    3. Re-render the 9 flagged videos, keeping their looks, except Shadow & Light, which gets a new look.
    4. Re-render Valkyrie Ascent with a new look.

---

Earlier session (planning), kept for the record:

## Context

- User runs a NCS-style music channel (StaticTrapeze). Wants beautiful 1440p60 visualizer
  videos, ~20 visual variants, one main scene per song plus an optional drop scene, random
  per song, launched by double-clicking a script and picking songs.
- A separate agent (GLM) works in `%USERPROFILE%\Videos\StaticTrapeze Youtube` on its own
  `music_pipeline.py`. **Do not read its plan/script and never write in that folder.**
  It is only the read-only source of the 38 song `.mp4` files.
- This project lives in `%USERPROFILE%\Videos\StaticTrapeze Visualizer`. It is not its own
  git repository (the user's home folder is one, by accident of layout: do not commit there).
- User preference: **no subagents**. Do the work inline.

## State

| area | status |
|---|---|
| Audio analysis, GPU engine, post chain, encoder | Done and verified. Unchanged this session. |
| 20 scenes | Done. All reviewed on stills, in all 16 palettes, and measured over a whole song. Numbers in `PLAN.md` section 8. |
| Look-dev and QA tool (`stviz/preview.py`) | Done. New this session: `strip`, `matrix`, `qa`, `reel`. |
| Showreel for the user | `previews/showreel.mp4`: all 20 scenes, 9 s each, 1440p60, with audio. |
| Whole-song samples for the user | `previews/sample - *.mp4`: complete songs rendered through the reference pipeline at upload quality, with title card, drop scene and `.look.json`. This is what the finished tool produces. |
| Plan, scene guide, config, launcher, tests | Up to date with everything below. |
| Code still to write | `stviz/looks.py`, `overlay.py`, `pipeline.py`, `__main__.py` (`PLAN.md` section 6). |
| Proof the tests are passable | `reference/`: 6.1 to 6.3 and `parse_selection`, written literally from the plan. `reference\run_acceptance.py` prints `ALL PASSED`. Not wired in. |

Acceptance today (`tests\acceptance.py`): 1 and 2 PASS, 3 to 7 TODO (the modules do not exist).

## What this session changed, and why

1. **Reviewed the 8 unreviewed scenes** (aurora, ocean, clouds, orbit, tunnel, gridrun, kifs,
   cubes). All good on stills. All 20 are inside the frame budget.
2. **Built whole-song QA** because stills hid two real defects:
   - `nebula` flew through empty space for 19 % of a song and was *darker* in drops than
     outside them. Reworked: a corridor kept clear along the flight path, gas that never thins
     to nothing, dust lanes, faint clouds at infinity. Now 0 % empty, drops 2x brighter.
   - `tunnel` flashed the whole frame up to 5 times a second for a quarter of the song (ribs
     sweeping past the lens). Ribs now fade before they reach the lens, wall light is steady,
     rib spacing wider, flight a little slower. Worst second is now 1 flash.
   - `clouds` (lightning on every kick), `cubes` (towers popping up in one frame, roof-skimming
     camera) and `kifs` were over or on the limit; each is fixed at the source.
3. **Flashing is now a measured rule**: at most 3 flashes per second over a quarter of the
   picture (broadcast photosensitivity guideline). `preview qa` reports it. All 20 pass.
   - It is measured on "Break The Sky", the hardest-hitting of the 38 songs. "Sea of Glass",
     the look-dev song, turned out to be the gentlest; `aurora` and `ridgeline` passed on it
     and failed on the hard one. Both fixed, plus small margins on `clouds`, `kifs`, `ribbons`
     and the house bloom pump (`gl.HOUSE["bloom_kick"]` 0.20 to 0.14).
   - `clouds` could paint the whole cloud deck white for a single frame when a lightning cell
     sat under the camera (old look: `previews/strip_clouds_flash.png`). Lightning is now far
     away and small, and `qa` has a `jump` column that catches single-frame pops.
   - The pipeline spec (6.3) now runs the same check on every rendered video and records the
     result in the `.look.json`, since no test song covers every song x scene x palette x seed.
4. **Palette check**: every scene rendered in every palette (`previews/matrix_*.png`). No
   combination needed excluding, so the picker stays simple.
5. **Known nits closed**: mandala crown no longer clips the frame at drops (the piece pulls
   back). Title over bright corners (ink, ridgeline) is handled by a scrim in the title card
   spec instead of per-scene changes. Eclipse and scope on light palettes checked: fine.
6. **Plan fixes found by writing the reference**:
   - Title affinity must match at word starts ("low" was matching "Hal-low-een").
   - The affinity test was a coin flip (expected 50 hits, threshold 40); it now uses a title
     that matches one scene, and a second test covers the word-start rule.
   - Title card spec gained the scrim and was rendered for the first time
     (`previews/title_card.png`): the layout numbers hold up.
   - Menu spec gained console-encoding and pre-flight checks.

## Next steps, in order

1. **User watches `previews/showreel.mp4` and the `previews/sample - *.mp4` videos** and names
   any scene to cut or change. To cut one: rename its file to start with `_`. Nothing else
   needs touching. To keep a scene for drops only, set its `"roles"` to `["drop"]` (a
   candidate: `scope`, whose calm mode is the plainest main scene in the catalog).
2. Implement `PLAN.md` section 6 until `tests\acceptance.py` prints `ALL PASSED`. Fastest
   route: move the three reference modules into `stviz/`, put `parse_selection` into
   `stviz/__main__.py`, and write the rest of 6.4 (menu, progress, batch loop).
3. Manual checks in `PLAN.md` section 7 (draft render, one `high` render uploaded unlisted).

## Left as is, on purpose

- `blob` and `bokeh` are the darkest scenes (mean brightness 15 and 19 of 255): a small hero on
  a black stage. They read as intentional and pass every check. `blob` gained drifting dust
  for depth; anything more would be a taste change, not a fix.
- `ribbons` reaches exactly 3 flashes per second for one second of the hard song. Inside the
  limit, no margin.
- `blob` sometimes goes smooth over part of its surface in a drop (spikes follow the spectrum,
  and a quiet band leaves its patch bare): `previews/strip_blob_drop.png`, t = 58 and 73. It
  reads as the fluid breathing.
- `scope` in calm passages and `smoke` in calm passages are sparse. Their drop modes are strong.
- `cubes` at a drop turns the lower third pale when the bass towers rise. They now rise over
  about eight frames instead of one; it is inside every limit and it is the point of the scene.

## What is in `previews/`

| file | what |
|---|---|
| `showreel.mp4` | All 20 scenes, final shaders. |
| `sample - <song>.mp4` + `.look.json` | Whole songs through the reference pipeline. |
| `catalog_drop.png`, `catalog_calm.png` | Every scene at one moment: the visual baseline. |
| `sheet_0.png` to `sheet_3.png` | Every scene at calm, groove and drop. |
| `matrix_<scene>_drop.png` | Each scene in all 16 palettes. |
| `title_card.png` | The title card of section 6.2 over four scenes. |
| `strip_nebula*.png`, `strip_clouds_flash.png`, `strip_ridgeline_flash.png` | "Before" pictures of the defects fixed this session. |
| `strip_cubes_flash.png`, `strip_kifs_flash.png`, `strip_ribbons_flash.png`, `strip_blob_drop.png` | Consecutive frames at the moments `qa` pointed to. |
| `analysis/` | Analysis pictures of 9 songs (drop detection). |
| `old/` | Work-in-progress pictures from the first session. Stale: scenes have changed since. |

## Known wrinkle

Drop detection sits on thresholds, so a borderline section can differ between a 30 fps and a
60 fps analysis of the same song ("Break The Sky": three drops at 30 fps, two at 60). Uploads
are always analysed at 60 fps, so it only means a `draft` render may place the drop scene
differently. `analyze.py` was left alone.

## Open questions for the user

- Happy with the emblem as the centre image (cover art has burned-in title text)?
- Title card: intro only (default) or for the whole video?
- Keep trimming the ~7 s of padded silence at the end of songs (default yes)?

## Useful commands

```powershell
cd "$env:USERPROFILE\Videos\StaticTrapeze Visualizer"
$env:PYTHONPATH = (Get-Location).Path
.\.venv\Scripts\python.exe tests\acceptance.py
.\.venv\Scripts\python.exe -m stviz --songs "Sea of Glass" --quality draft
.\.venv\Scripts\python.exe -m stviz.preview qa --scenes tunnel,cubes --where 3
.\.venv\Scripts\python.exe -m stviz.preview strip nebula --step 12 --seed 0.81
.\.venv\Scripts\python.exe -m stviz.preview reel
```