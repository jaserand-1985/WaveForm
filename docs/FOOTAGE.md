# Footage: pictures from another program

The look **Footage** (`shaders/scenes/footage.glsl`, Look → Pick) shows a video made elsewhere, such as in Unreal Engine or Blender,
in place of a picture WaveForm draws. WaveForm adds the song's sound, the glass logo at the beginning and the end, the check for
flashes, and everything else a video has (the queue, going on after a stop, making a part again).

It may be one file for the whole song, or pieces: a file for each part that the other program draws, and a look of WaveForm's for the
rest. Which of the two draws what is decided with [UNREAL_OR_WAVEFORM.md](UNREAL_OR_WAVEFORM.md).

## Footage for some parts of a song

1. **Look → Story**: give the parts that the other program draws the look Footage, and the others a look of WaveForm's.
2. Under the gallery WaveForm says from when to when the song shows footage and has none. These are the seconds to draw. They go on
   for up to 2 seconds after the part, while the next look comes in.
3. Add each file with the second of the song where it begins. The field holds the first second that has none.

- A piece shows from its second on until it ends or the next one begins. It begins on the video's frame that is nearest to its second,
  the one on which a drop set to the same second lands.
- Two that begin on the same frame: the first of them would never show, so no video is made while the look is on screen between them and
  the next one, and the message names them. They are kept all the same, for it depends on the quality: a draft has 30 frames a second in
  place of 60, and two that begin a sixtieth apart meet there only. Two at the same thousandth of a second are not taken at all.
- Footage has to be there only while the look is on screen, coming and going included. Everywhere else none is needed, and a file that
  is too long is no harm. Where some is missing no video is made, and the message names the seconds and the file that ends too soon.
- **Joins.** A look of WaveForm's and footage blend as two looks of a story do: a drop cuts in as it lands, everywhere else one look opens
  out of the other. Two pieces that follow each other are cut, frame to frame, which nobody sees when the second goes on with the
  picture the first ends with. For a dissolve let the first go on after the second has begun: it takes as long as both have pictures, a
  second at most, and is over with the last frame of the shorter one. For a cut on a drop let it end there.
- Every frame depends on its moment alone. Make a part again, going on after a stop, pictures and Play work across every join.
- **Make a part again** needs the footage of the frames that it draws: the part, 2 seconds before it and 1 after it (2.5 to 5 more before
  it where a look reads its own past). The rest of the video is copied, so the files that made it may be gone.

## What a file has to be

- It starts with the moment of the song that it is given (from the first one on, the song's silence too, if it is one for the whole
  song) and lasts as long as the look is on screen. At the song's end a second too short is let pass, and the last frame stays.
  Anywhere else only a tenth of a second is, where a file begins as well as where it ends: it may have a frame or two less than it was
  meant to have.
- Any size and frame rate that ffmpeg reads, an uneven one such as a phone's too: each frame shows when the file says it comes, counted
  from the file's first picture. For that WaveForm reads through the whole file once, 2 to 3 s for 4 to 5 GB, and keeps what it found in
  `.cache/footage` until the file changes. It is scaled to fill the picture, and what stands over at the sides or at the top is cut
  off. Best is the size and rate the video is made with (2560 × 1440, 60 a second).
- An .mp4, .mov, .mkv or .webm. In an .avi (or a .ts, which only the command takes) ffmpeg does not find a moment, so it is read from its
  beginning after every jump: right, but slow in Play. A file that was cut without being encoded again shows from its first whole
  picture on.
- It says when each of its pictures comes, or it is refused. Where the file leaves that out for some of them, their times come from:
  - the steps in which the file is read, if these are even all through and every time that it does say has a place of its own in them
    (most .avi files);
  - else what the decoder tells of every picture. In an .avi with pictures left out it does not know the last few: these follow one
    after another at the .avi's own rate, unless the file says that one comes later. Any other file is refused if a single picture has
    no time.
  - A bare stream (.h264, .hevc) says nothing, so it is refused: ffmpeg takes any of them for 25 a second.
- A file that ffmpeg finds broken is refused when it is chosen. If one breaks off all the same, making the video stops and says so.
  Only at the very end up to three pictures fewer than the file says are let pass, and the last one that is there stays.
- Full quality: it is encoded once more. `libx264 -crf 8 -preset fast -pix_fmt yuv444p` or finer is enough. BT.709, and marked so.
- Its own sound is not used.
- No text or logo of its own at the beginning: the glass logo opens over the first seconds, if Settings have one.

## WaveForm's own light in the film's sky

The look **Footage, open sky** (`shaders/scenes/footage_sky.glsl`) shows the same files and draws two things into their sky: stars, some of
which brighten with the notes, and lightning that comes down behind the hills. Everything that stands before the sky stays before them.
Beside a file `night.mp4` it looks for two more, and shows a file that has none of them as it is:

- `night.sky.mp4`: as long as the film, with as many frames a second. White where nothing stands before the open sky, black where
  something does, gray for thin cloud and the edges of things. For stars a cloud is something; for lightning, which lights the clouds, it is not.
- `night.sky.json`: `{"fps": 30, "view": [[93.5, 0.1, 0.64, 1.0], …], "bolts": [[2.06, 110, 23, 0.85], …]}`
  - `view`, for each frame of the film: the way the camera looks round the horizon and up from it, in degrees; half the width of the
    picture at a distance of one (18 mm / focal length for a film 36 mm wide); and how many of the stars are out, 0 to 1. Round the horizon
    counts from the world's x to its y. A camera that is rolled sideways has no place in it.
  - `bolts`: the second of the film when one strikes, where round the horizon and how high above it, in degrees, and how bright (1 is a
    near one).

A strike flashes three times: at once, after 0.085 s and after 0.205 s, then glows for a second. The formula is `struck()` in the look. Let
the other program's light follow it too: a lamp from that side, as strong, so that ground, water and people light up in the same frame.
The camera's exposure should not follow it.

A film has to show how far the song is by itself (`docs/ART_DIRECTION.md`, 4b). A song without a film shows this sky alone, and a thin moon that
crosses it once from the first second to the last.

## In the app

Pick the look, or a story that has it. The row under the gallery names the song's files, each with its beginning, size, speed and length.
**Another begins at** and **Choose…** add one. The time there is where the first one is missing, and nothing can be chosen until WaveForm
has worked that out. Where a file begins at that very moment the button says **Replace…**; with nothing missing that is the first file's
beginning, so set another time to add one. **Remove** forgets one. All this is judged for the **Quality** chosen beside Render, and again when
a file, the song or a setting changes that it depends on. If it cannot be judged the row says why and has **Try again**.

A file that is chosen is read before it is saved, a few seconds. Meanwhile the song's files cannot be changed, a render of that song waits,
and WaveForm closes only when it is done. (**Close now** does not wait: the change may be saved then or not.) If it cannot be saved the
song keeps what it had. It is not made with that when its turn in the queue comes: the queue stops there and says why. Choose the footage
again, or press Render to have this one song made with what it had. Any other song whose footage could not be saved stops the queue in its own
turn, also after WaveForm was closed and opened again. The files stay where they are; only their paths are kept, in `user.json` under `footage`, by the song's title:

```json
"footage": {
  "A Song": "D:\\films\\whole song.mp4",
  "Another Song": [{"file": "D:\\films\\first drop.mp4", "at": 42.5}, {"file": "D:\\films\\last drop.mp4", "at": 131.25}]
}
```

A file on its own begins with the song.

The `.look.json` beside a video says which files its picture is made of:

| Key | What it holds |
| --- | --- |
| `footage` | when the whole video was made, for each file: `file`, `at`, its size in `bytes`, and when it was `written` (seconds since 1970), which tell two files of one name apart |
| `footage_redone` | for each part made again since, the oldest first: `from`, `to` and the `footage` the song had then, an empty list for none |

`from` and `to` are seconds of the song: the part has the frame at `from` and those after it, not the one at `to`. For a moment take the last
entry that covers it, and `footage` where none does. Each names all the files that the song had, on screen there or not. A video made
before there were pieces has its file's path alone, which begins with the song.

## The two commands

`WaveForm.exe --engine --root <folder> <command>` reads a request from its input and answers with one line of JSON.

- `footage`: `{"song": <title>}` tells what a song has. `"set"` gives it others: a file, a list as in `user.json`, or null for none.
  Refused are a new file that cannot be read, a piece that is new or moved and begins after the song, and two at one thousandth of a
  second. What the song has already may stay, so that pieces can be taken away one by one when files are gone or the song is shorter now.
  With `"check": true` as well it is judged and not written; with `"checked": true` it is written and not judged, and `title` and `footage`
  are the whole answer (the app does the one and then the other). `"look"`, `"drop_look"` and `"parts"` name the look as for `still`
  (`{"look": "first_light", "parts": {"drop": "footage", "last": "footage"}}`), and only what that look shows is judged; without them the whole song is. `"quality"` is the one the video will have (the one
  chosen in the app without it): a draft has half the frames, and what is just long enough for one can be a frame short for the other.

| Key | What it holds |
| --- | --- |
| `title`, `footage` | the song, and its files as `user.json` keeps them |
| `pieces` | for each: `file`, `at`, `about` (`width`, `height`, `fps`, `seconds`) or `problem`, why it cannot be read |
| `missing` | `[from, to]` in seconds of the song, each time that the look shows footage and there is none: what is still to be drawn |
| `problem` | why no video can be made with it, in words |
| `about` | what the first file is |
| `fps` | the frames a second it was judged at |

- `score`: `{"song": <title or file>, "fps": 60, "out": <file.json>}` writes the song down, so that the other program can move with it:

| Key | What it holds |
| --- | --- |
| `fps`, `frames`, `seconds` | the frames that the video will have |
| `drums` | `[seconds, how strong, 1 for a deep one … 0 for a high one]`, each hit: every sudden sound, notes too, or the song's drums only (below) |
| `real_drums` | whether `drums` and the curve `kick` are the song's real drums |
| `drops`, `parts` | the drops (each with where it ends), and the song's parts from its opening to its ending |
| `curves` | a number for each frame, 0 to about 1: `level`, `bass`, `mid`, `high`, `energy`, `loud`, `kick`, `hit`, `build`, `impact` |

The drops are the ones the song's other looks use, those set by ear in the Drops sheet too.

**A drum in the picture must move on drums only.** Ask for `"real_drums": true`: then `drums` holds the song's kicks, snares and toms, and no
note, voice or click. Without it the switch in Settings (Real drums) decides. It needs the drum model, which `drums` with `"fetch": true`
downloads once (146 MB). For light that should answer notes as well, write the song down a second time with `"real_drums": false`.

## What such a video needs

- **Light on the beat.** Flashes have no limit. WaveForm counts them in the finished video and says when there are more than three a
  second over a quarter of the picture, which can set off seizures in some viewers.
- **Motion that comes from the song's time**, not from frame to frame, so that any part can be drawn again on its own.
- **How far the song is**, shown by one thing in the picture's own world, as every look does (`docs/ART_DIRECTION.md`).
