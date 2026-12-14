r"""A few seconds round every drop of every song, one after another: the quickest way to check by ear
that each drop's ring, flash and camera hit land on the drop itself. It renders with each song's
saved look, small and fast.

    python tools\drop_reel.py                 # every song  -> previews/review/drop_check_1.mp4, _2, ...
    python tools\drop_reel.py "Song,Song"     # only these  -> previews/review/drop_check_1.mp4, ...

On every clip: the song's title, the drop's time and what it is (a main drop with its ring, or a soft
drop that only flashes), and a big running clock of the song's own time in tenths of a second, which
turns yellow at the frame the drop is set to. A drop that is in the wrong place: read the clock where
it should be, and put that time in config.toml [drops].

It also writes previews/review/drop_check.md: every clip as one line to fill in (leave a line that is
right as it is). Each drop is shown from 3.5 s before to 2.5 s after. A song's clips stay in one
part, and a part stays near 20 MB (the review channel takes files under 30 MB).
"""
import json
import subprocess
import sys
import tempfile
import tomllib
import types
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT))
from PIL import Image, ImageDraw, ImageFont                       # noqa: E402

from stviz import preview as P                                    # noqa: E402
from stviz.encode import open_encoder                             # noqa: E402
from stviz.analyze import events_of                               # noqa: E402

from stviz.config import load as _load_cfg  # noqa: E402
cfg = _load_cfg()                                                # config.toml, then user.json; "~" expanded
OUT, DST = ROOT / cfg["output_dir"], ROOT / "previews" / "review"
W, H, BEFORE, AFTER, LIMIT = 960, 540, 3.5, 2.5, 40e6     # LIMIT: of the pieces; joined they are under half of it
songs = sorted(p for p in Path(cfg["songs_dir"]).iterdir() if p.suffix.lower() in (".mp4", ".m4a", ".flac", ".mp3", ".wav"))
if len(sys.argv) > 1:
    want = {s.strip().lower() for s in sys.argv[1].split(",")}
    songs = [p for p in songs if p.stem.lower() in want]

font, big = ImageFont.load_default(round(H * 0.045)), ImageFont.load_default(round(H * 0.11))
parts, listing = [], []


def stamp(t: float) -> str:
    """Seconds as the clock on the clips shows them: m:ss.t, truncated like a player's clock, not rounded."""
    d = int(t * 10 + 1e-6)
    return f"{d // 600}:{d // 10 % 60:02d}.{d % 10}"


def card(title: str, t0: float, kind: str, now: float, hit: bool):
    """The clip's overlay at song time `now`: the title line, and the running clock (yellow once the drop has hit)."""
    img = Image.new("RGBA", (W, H), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    d.text((round(W * 0.02), round(H * 0.03)), f"{title}   {stamp(t0)}   {kind}", fill=(255, 255, 255, 255), font=font,
           stroke_width=round(H * 0.004), stroke_fill=(0, 0, 0, 255))
    d.text((round(W * 0.02), round(H * 0.85)), stamp(now), fill=(255, 225, 60, 255) if hit else (255, 255, 255, 255),
           font=big, stroke_width=round(H * 0.008), stroke_fill=(0, 0, 0, 255))
    return img


with tempfile.TemporaryDirectory() as tmp:
    for song_path in songs:
        side = OUT / f"{song_path.stem}.look.json"
        look = json.loads(side.read_text(encoding="utf-8")) if side.is_file() else {}
        scene, ring = look.get("main", "eclipse"), (look.get("circle") or "circle_none").removeprefix("circle_")
        a = types.SimpleNamespace(song=str(song_path), fps=60, res=f"{W}x{H}", samples=2, scene=scene, no_disc=False,
                                  ring=ring, palette="cover", seed=float(look.get("seed", 0.37)))
        song = P.load_song(a.song, a.fps)
        f = song.f
        eng = P._engine(a)
        world = P._load(eng, scene)
        P.dress(eng, song, a, world)
        circle, pal = P._ring(eng, world, a), P._pal(song, world, a)
        for k, (fa, _, main) in enumerate(events_of(f)):              # each drop on its own frame, as the video has it
            t0 = fa / f.fps
            i0, i1 = max(0, fa - round(BEFORE * f.fps)), min(f.n, fa + round(AFTER * f.fps))
            kind = "MAIN drop: ring" if main else "soft drop: flash, no ring"
            shown = None
            out = Path(tmp) / f"{len(parts):03d}.mp4"
            enc = open_encoder(str(out), W, H, f.fps, song.path, (i1 - i0) / f.fps, start=i0 / f.fps, crf=27, preset="veryfast")
            for i in range(i0, i1):
                fade = min(1.0, (i - i0 + 1) / (0.2 * f.fps), (i1 - i) / (0.2 * f.fps))
                state = (stamp(i / f.fps), i >= fa)                     # the clock moves on a tenth; yellow from the drop's own frame
                if state != shown:
                    shown = state
                    eng.set_overlay(card(song.name, t0, kind, i / f.fps, state[1]))
                enc.stdin.write(eng.frame(f, i, world, pal=pal, seed=a.seed, fade=fade, overlay=0.9, circle=circle))
            enc.stdin.close()
            enc.wait()
            parts.append(out)
            listing.append((song.name, k + 1, t0, main))
            print(f"{song.name}: {t0:.2f} s  {kind}", flush=True)
        if not f.drops:
            print(f"{song.name}: no drop found", flush=True)
        eng.close()

    # Join the pieces into parts under the size limit, with the concat FILTER: every piece is decoded with its own
    # decoder and resampled to one rate. (The concat demuxer decoded every piece with the first piece's settings, and
    # the songs are 44.1 or 48 kHz: a 44.1 kHz song after a 48 kHz one played 9 % fast and its drops sounded early.)
    DST.mkdir(parents=True, exist_ok=True)
    groups, size, where = [[]], 0, {}
    for name in dict.fromkeys(x[0] for x in listing):            # a song's clips stay together in one part
        mine = [p for p, x in zip(parts, listing) if x[0] == name]
        total = sum(p.stat().st_size for p in mine)
        if size + total > LIMIT and groups[-1]:
            groups.append([])
            size = 0
        groups[-1] += mine
        size += total
    for n, group in enumerate(g for g in groups if g):
        out = DST / f"drop_check_{n + 1}.mp4"
        ins = [x for p in group for x in ("-i", str(p))]
        graph = "".join(f"[{k}:v][{k}:a]" for k in range(len(group))) + f"concat=n={len(group)}:v=1:a=1[v][a];[a]aresample=48000[ar]"
        subprocess.run(["ffmpeg", "-v", "error", "-y", *ins, "-filter_complex", graph, "-map", "[v]", "-map", "[ar]",
                        "-c:v", "libx264", "-preset", "fast", "-crf", "27", "-pix_fmt", "yuv420p",
                        "-c:a", "aac", "-b:a", "128k", "-movflags", "+faststart", str(out)], check=True)
        first, last = parts.index(group[0]), parts.index(group[-1])
        print(f"{out}  {out.stat().st_size / 1e6:.1f} MB  ({listing[first][0]} .. {listing[last][0]})", flush=True)
        for q in range(first, last + 1):
            where[q] = n + 1

    # The sheet to fill in: one line per clip, in the order they play.
    lines = ["# Drop check", "",
             "Leave a line as it is when the drop is right. Otherwise write after the arrow, any of:", "",
             "- the right time, read off the big clock (like `1:05.8`)",
             "- `ring` or `no ring`, when the timing is right and only that is wrong",
             "- `not a drop`, to remove it",
             "", "A drop that is not shown at all goes on the song's `missing:` line, with `ring` or `no ring`"
             " (like `1:42.4 ring`).", ""]
    for q, (name, k, t0, main) in enumerate(listing):
        if k == 1:
            if q:
                lines += ["- missing: ", ""]
            lines += [f"## {name}  (part {where.get(q, '?')})"]
        lines += [f"- {stamp(t0)} {'ring' if main else 'no ring'} -> "]
    lines += ["- missing: ", ""] if listing else []
    sheet = DST / ("drop_check.md" if len(sys.argv) < 2 else "drop_check_some.md")
    sheet.write_text(chr(10).join(lines), encoding="utf-8")
    print(sheet, flush=True)
