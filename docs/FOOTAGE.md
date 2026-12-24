# Footage: pictures from another program

The look **Footage** (`shaders/scenes/footage.glsl`, Look → Pick) shows a video made elsewhere, such as in Unreal Engine or Blender,
in place of a picture WaveForm draws. WaveForm adds the song's sound, the glass logo at the beginning and the end, the check for
flashes, and everything else a video has (the queue, going on after a stop, making a part again).

## What the file has to be

- It starts with the song's first moment (its silence too) and lasts as long as the song. A second too short is let pass: the last frame
  stays. Anything shorter makes no video, and the app says so.
- Any size and frame rate that ffmpeg reads. It is scaled to fill the picture, and what stands over at the sides or at the top is cut
  off. Best is the size and rate the video is made with (2560 × 1440, 60 a second).
- Full quality: it is encoded once more. `libx264 -crf 8 -preset fast -pix_fmt yuv444p` or finer is enough. BT.709, and marked so.
- Its own sound is not used.
- No text or logo of its own at the beginning: the glass logo opens over the first seconds, if Settings have one.

## In the app

Pick the look, press **Choose…** in the row under the gallery. The file stays where it is; only its path is kept (`user.json`,
`footage`, by the song's title). **Remove** forgets it.

## The two commands

`WaveForm.exe --engine --root <folder> <command>` reads a request from its input and answers with one line of JSON.

- `footage`: `{"song": <title or file>}` tells `{"title", "footage", "about": {"width", "height", "fps", "seconds"}, "problem"}`;
  with `"set": <file>` the song gets this footage, with `"set": null` none. A file that is no video is refused.
- `score`: `{"song": <title or file>, "fps": 60, "out": <file.json>}` writes the song down, so that the other program can move with it:

| Key | What it holds |
| --- | --- |
| `fps`, `frames`, `seconds` | the frames that the video will have |
| `drums` | `[seconds, how strong, 1 for a deep one … 0 for a high one]`, each hit |
| `drops`, `parts` | the drops (each with where it ends), and the song's parts from its opening to its ending |
| `curves` | a number for each frame, 0 to about 1: `level`, `bass`, `mid`, `high`, `energy`, `loud`, `kick`, `hit`, `build`, `impact` |

The drops are the ones the song's other looks use, those set by ear in the Drops sheet too.

## What such a video needs

- **At most three flashes a second** over a quarter of the picture. WaveForm counts them in the finished video, but by then the other
  program has done its work: let what lights up much of the picture follow hits that are 0.4 s apart or more.
- **Motion that comes from the song's time**, not from frame to frame, so that any part can be drawn again on its own.
- **How far the song is**, shown by one thing in the picture's own world, as every look does (`docs/ART_DIRECTION.md`).
