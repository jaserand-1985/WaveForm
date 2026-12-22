"""Compare finished video frames of the two engines, for every scene, on a temporary synthetic song.

Both engines decode the song, work out its look and draw it by themselves. Needs a graphics card with OpenGL 3.3.
--keep DIR saves each pair that differs the most in its case. --only TEXT draws the cases with that in their name.
"""
import argparse
import json
import subprocess
import sys
import tempfile
import threading
import time
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

import numpy as np
from PIL import Image

from parity_cover import barred_badge, synthetic_cover
from parity_phase2 import REPO, analyze as A, write_song
from stviz import cover, gl, lyrics, mood, overlay

EXE = REPO / "engine/target/debug/examples/frames.exe"
TITLE = "Frames"
WORKERS = 3                                                 # pairs of engines at a time
# The curves the engines work out of a song differ in the sixth digit. That moves a rounding here and there by one level of
# 255, and the edges of ray-marched shapes (cubes, blob, ocean) by more: Python's own frames move further when its inputs
# are changed by one part in a million. So these are the shares of one frame's pixels that may differ at all, and by over 2.
CHANGED, OVER = 0.02, 0.0005
# Lyrics take little of a frame and are drawn here on looks without such shapes, so these cases are held to less.
SUNG = 0.001, 0.00002
PINS = [9.0, "17 soft"]
# One row and two, word times and none, a pause after which the screen is clear, letters the font lacks.
LRC = """[00:04.00]Take me to your light
[00:06.00]<00:06.00>Don't <00:06.50>ever <00:06.90>look <00:07.30>away <00:07.80>
[00:08.60]And every signal that we ever sent is falling back to where the silence always used to be, and still we send
[00:12.30]We are waves tonight
[00:14.60]
[00:19.00]Déjà vu, 夢の中で
[00:21.50]To the last light
"""
SCENES = sorted(p.stem for p in (REPO / "shaders/scenes").glob("*.glsl"))
RINGS = [s for s in SCENES if s.startswith("circle_")]
WORLDS = [s for s in SCENES if not s.startswith("circle_")]


def song() -> np.ndarray:
    """25 s: quiet notes, a drop at 9 s, a break at 15 s, a second drop at 17 s, then a quiet end. Left and right differ."""
    sr = A.SR
    x = np.random.default_rng(7).normal(0, 0.0008, (25 * sr + 111, 2))
    t = np.arange(int(sr * 0.44)) / sr
    for i in range(1, 48):
        j = i * sr // 2
        loud = 9 <= i / 2 < 15 or 17 <= i / 2 < 22
        note = np.sin(2 * np.pi * [330, 493, 554, 740, 880][i % 5] * t) * np.exp(-t / 0.29)
        kick = np.sin(2 * np.pi * (52 * t + 3 * (1 - np.exp(-t / 0.03)))) * np.exp(-t / 0.08)
        hat = np.random.default_rng(i).normal(0, 1, len(t)) * np.exp(-t / 0.02)
        x[j:j + len(t), i % 2] += (0.30 if loud else 0.12) * note
        x[j:j + len(t), 1 - i % 2] += (0.10 if loud else 0.03) * note
        x[j:j + len(t)] += ((0.55 if loud else 0.06) * kick + (0.05 if loud else 0.004) * hat)[:, None]
        if loud:
            x[j:j + len(t)] += 0.12 * np.sin(2 * np.pi * 110 * t)[:, None]
    return x


def cases(badge: str, title: str) -> list[dict]:
    """Every scene on its own, then what only shows with two scenes, other settings, other rates or a larger picture."""
    def shots(fps, *moments, run=1, mix=lambda k: 0.0, fade=1.0, overlay=0.0):
        """The frames at these moments (seconds), each after the run - 1 before it: a feedback scene needs its past."""
        out = []
        for k, t in enumerate(moments):
            last = min(round(t * fps), 25 * fps - 1)
            out += [dict(i=i, mix=mix(k), fade=fade, overlay=overlay, keep=i == last) for i in range(max(0, last - run + 1), last + 1)]
        return out

    def case(name, main, ring="circle_none", drop=None, *, palette="cover", size=(320, 180), samples=2, fps=30, frames=None, config=None, **more):
        return dict(name=name, main=main, ring=ring, drop=drop, palette=palette, size=size, samples=samples, fps=fps, seed=0.37,
                    frames=frames, config={"drops": {TITLE: PINS}, **(config or {})}, **more)

    # quiet, just before the drop, its first frames, a kick inside it, the soft drop's rise, the end
    moments = (4.03, 8.9, 9.0, 9.1, 12.55, 17.07, 24.9)
    out = []
    palettes = ["cover", "emblem", *sorted(gl.palettes())]
    for k, scene in enumerate(WORLDS):
        run = 5 if gl.scene_meta(scene).get("feedback") else 1
        out.append(case(scene, scene, RINGS[k % len(RINGS)], palette=palettes[k % len(palettes)], frames=shots(30, *moments, run=run)))
    for ring in RINGS:
        out.append(case(f"ring {ring}", "ocean", ring, frames=shots(30, *moments)))     # it mirrors the ring as well
    fades = dict(mix=lambda k: [0.0, 0.0005, 0.35, 1.0][k], run=3)
    at = (8.5, 9.0, 9.2, 12.5)
    out += [
        case("two worlds", "aurora", "circle_bars", "ocean", frames=shots(30, *at, **fades)),
        case("two worlds, the first reads its past", "_smoke", "circle_dots", "crystal", frames=shots(30, *at, **fades)),
        case("two worlds, the second reads its past", "nebula", "circle_wave", "_scope", frames=shots(30, *at, **fades)),
        case("default look into a world", "default_v4", "circle_none", "clouds", frames=shots(30, *at, **fades)),
        case("two looks, each with its ring", "ocean", "circle_spikes", "voltage", drop_ring="circle_none", frames=shots(30, *at, **fades)),
        case("a world into a default look, each with its ring", "clouds", "circle_wave", "default_v3", drop_ring="circle_bars",
             frames=shots(30, *at, **fades)),
        case("no ring", "ocean", None, frames=shots(30, *moments)),
        case("no cover", "bokeh", bare=True, frames=shots(30, *moments)),
        case("title and fade", "saturn", title=title, frames=shots(30, 1.0, 9.1, fade=0.6, overlay=0.8)),
        case("equalizer badge", "default_v4", tuning={"equalizer": True}, config={"look": {"badge": badge}}, frames=shots(30, *moments)),
        case("own framing", "default_v3", tuning={"fit": 0.5, "vignette": 0.4, "brightness": 1.4}, frames=shots(30, *moments)),
        case("own colors", "eclipse_ii", tuning={"hue": 40.0, "vivid": 1.3}, config={"look": {"cover_recolor": True}}, frames=shots(30, *moments)),
        case("softer reactions", "voltage", config={"react": {"camera": 0.4, "kick_light": 0.5, "flash": 0.2}}, frames=shots(30, *moments)),
        case("60 fps, one sample", "voltage", fps=60, samples=1, frames=shots(60, *moments)),
        case("24 fps, four samples", "mandala_ii", fps=24, samples=4, frames=shots(24, *moments)),
        case("60 fps, soft drop", "nebula", fps=60, frames=shots(60, 16.95, 17.0, 17.05, 17.1, 17.2)),
        case("odd size", "periapsis", size=(333, 187), frames=shots(30, *moments)),
        case("1080p default look", "default_v4", size=(1920, 1080), fps=60, frames=shots(60, 9.0, 12.55)),
        case("1080p world", "voltage", "circle_spikes", size=(1920, 1080), fps=60, frames=shots(60, 9.0, 12.55)),
        case("1080p particles", "magnetar", size=(1920, 1080), fps=60, frames=shots(60, 9.0, 12.55)),
    ]
    # the title giving way, a line coming in, being sung, giving way to the next, a drop, two rows, a pause, the end
    sung = (3.2, 4.05, 5.2, 6.1, 7.1, 8.75, 9.0, 10.2, 11.8, 12.45, 14.7, 17.0, 17.65, 17.9, 19.1, 20.3, 24.2)
    card = dict(title="Night Drive", artist="Some Artist", mode="always")
    for k, style in enumerate(lyrics.STYLES):
        for look, room, size in ((["default_v3", "default_v4"][k % 2], True, (640, 360)), (["saturn", "aurora", "bokeh", "crystal"][k], True, (640, 360)),
                                 ("default_v4", False, (333, 187))):
            named = f"lyrics {style}, {look}{'' if room else ', no room made'}"
            out.append(case(named, look, "circle_none" if look.startswith("default") else "circle_bars", size=size, card=card,
                            lyrics=dict(lrc=LRC, style=style, room=room), frames=shots(30, *sung)))
        out.append(case(f"lyrics {style}, 1080p", ["default_v4", "voltage"][k % 2], size=(1920, 1080), fps=60, card=card,
                        lyrics=dict(lrc=LRC, style=style, room=True), frames=shots(60, 7.1, 10.2, 11.8, 12.4)))
    # more lines than either engine keeps pictures of, then the first ones again
    many = "\n".join(f"[00:{k:02}.00]Line number {k}" for k in range(1, 24))
    out.append(case("lyrics of many lines", "aurora", "circle_dots", lyrics=dict(lrc=many, style="karaoke", room=True),
                    frames=shots(30, *(k + 0.2 for k in range(1, 24)), 1.2, 2.5)))
    out.append(case("lyrics over a drop scene", "default_v4", "circle_none", "clouds", size=(640, 360),
                    lyrics=dict(lrc=LRC, style="highlight", room=True), frames=shots(30, *at, **fades)))
    return out


def reference(case: dict, heard, part, art: Image.Image) -> np.ndarray:
    """The frames as stviz draws them, its engine set up as pipeline._render does."""
    f = A.project(heard, part, case["fps"])
    place = mood.place(mood.measure(f, art))
    w, h = case["size"]
    eng = gl.Engine(w, h, case["samples"])
    try:
        a, b, ring, drop_ring = (eng.load(case[k]) if case.get(k) else None for k in ("main", "drop", "ring", "drop_ring"))
        eng.song, eng.soft = gl.song_gain(place), gl.song_soft(place)
        asks = lambda scene, key: float(scene.meta.get(key, 0.0))
        eng.hit_soft, eng.ring_soft, eng.ring_hold = asks(a, "hit_soft"), asks(b or a, "ring_soft"), max(asks(a, "ring_hold"), asks(b or a, "ring_hold"))
        own = cover.tuning(case.get("tuning"))
        eng.react = cover.reacting(case["config"].get("react"), own)
        eng.cover_fit, eng.vignette, eng.cover_light = cover.framing(own)
        name, colors = cover.look_colors(art, case["palette"], own)
        if not case.get("bare"):
            look = case["config"].get("look", {})
            shown = colors if cover.recolored(own) or name in ("cover", "emblem") else None
            dress = lambda s: cover.dress(art, s.meta, name, gl.cover_px(h, a, b), shown, look.get("badge", ""), tuned=cover.recolored(own),
                                          disc=(own or {}).get("badge"), equalizer=bool((own or {}).get("equalizer")), fit=eng.cover_fit,
                                          badge_recolor=look.get("badge_recolor", True), cover_recolor=look.get("cover_recolor", False))
            back, disc = dress(a)
            eng.set_art(back)
            if b:
                eng.set_drop_art(dress(b)[0])
            eng.set_cover(disc)
        if case.get("title"):
            eng.set_overlay(Image.frombytes("RGBA", (w, h), Path(case["title"]).read_bytes()))
        pal = gl.hex_to_linear(colors)
        card, sung = case.get("card"), case.get("lyrics")
        if card:
            eng.set_overlay(overlay.title_card(w, h, card["title"], card["artist"]))
        if sung:                                            # as pipeline._render does
            eng.lyrics = lyrics.Track(eng, lyrics.parse_lrc(sung["lrc"], f.duration), sung["style"], pal, world=a.meta.get("disc_art") != "emblem")
            eng.layout = lyrics.LAYOUT if sung["room"] else (0.0, 1.0)
        out = []
        for s in case["frames"]:
            t = s["i"] / f.fps
            title = overlay.title_alpha(t, f.duration, card["mode"]) * (1.0 - eng.lyrics.presence(t)) if card else s["overlay"]
            px = eng.frame(f, s["i"], a, b, s["mix"], pal=pal, seed=case["seed"], fade=s["fade"], overlay=title, circle=ring,
                           circle_b=drop_ring)
            if s["keep"]:
                out.append(np.frombuffer(px, np.uint8).reshape(h, w, 3))
        return np.stack(out)
    finally:
        eng.close()


def compare(todo: list[dict], wav: Path, png: Path, keep: Path | None) -> list[dict]:
    """Draw these cases with both engines, at the same time, and measure how far apart they are."""
    art = Image.open(png).convert("RGB")
    rust = subprocess.Popen([EXE, REPO, wav, png], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True, encoding="utf-8")
    said = {}
    talk = threading.Thread(target=lambda: said.update(zip(("out", "err"), rust.communicate("".join(json.dumps(c) + "\n" for c in todo)))))
    talk.start()
    heard = A.listen(A.decode(str(wav)))
    part = A.drop_part(heard, PINS)
    want = [reference(c, heard, part, art) for c in todo]
    talk.join()
    assert rust.returncode == 0, said["err"]
    rows = [json.loads(line) for line in said["out"].splitlines()]
    for row, c, w in zip(rows, todo, want, strict=True):
        got = np.fromfile(c["out"], np.uint8).reshape(w.shape)
        gap = np.abs(got.astype(np.int16) - w).max(-1)
        each = lambda least: (gap > least).reshape(len(gap), -1).mean(-1)
        shown = [s["i"] / c["fps"] for s in c["frames"] if s["keep"]]
        row.update(name=c["name"], frames=len(w), worst=int(gap.max()), changed=float(each(0).max()), over=float(each(2).max()),
                   at=shown[int(gap.reshape(len(gap), -1).max(-1).argmax())], flat=[t for t, x in zip(shown, w) if int(x.max()) - int(x.min()) < 8])
        if keep:
            k = int(gap.reshape(len(gap), -1).mean(-1).argmax())
            Image.fromarray(np.concatenate([w[k], got[k]], 1)).save(keep / f"{c['name'].replace(' ', '_').replace(',', '')}.png")
    return rows


def main() -> None:
    args = argparse.ArgumentParser(description=__doc__)
    args.add_argument("--keep", type=Path)
    args.add_argument("--only", default="")
    args = args.parse_args()
    assert EXE.is_file(), f"Build the example first: {EXE}"
    if args.keep:
        args.keep.mkdir(parents=True, exist_ok=True)
    started = time.perf_counter()
    with tempfile.TemporaryDirectory() as td:
        tmp = Path(td).resolve()
        wav, png, badge, title = tmp / f"{TITLE}.wav", tmp / "cover.png", tmp / "badge.png", tmp / "title.raw"
        write_song(wav, song())
        synthetic_cover().save(png)
        barred_badge().save(badge)
        card = np.zeros((180, 320, 4), np.uint8)
        card[60:100, 40:200] = (90, 60, 30, 120)                    # premultiplied
        title.write_bytes(card.tobytes())
        todo = [c for c in cases(str(badge), str(title)) if args.only in c["name"]]
        for k, c in enumerate(todo):
            c["out"] = str(tmp / f"{k}.rgb")
        parts = [todo[k::WORKERS] for k in range(WORKERS) if todo[k::WORKERS]]
        with ProcessPoolExecutor(len(parts)) as pool:
            done = list(pool.map(compare, parts, [wav] * len(parts), [png] * len(parts), [args.keep] * len(parts)))
    rows = {r["name"]: r for part in done for r in part}
    for c in todo:
        r = rows[c["name"]]
        print(f"{r['name']:40} max {r['worst']:3} at {r['at']:5.2f} s  changed {100 * r['changed']:7.3f} %  over 2 {100 * r['over']:7.4f} %"
              + (f"  nearly flat: {', '.join(f'{t:.2f} s' for t in r['flat'])}" if r["flat"] else ""))
    print(rows[todo[0]["name"]]["card"])
    limits = {c["name"]: SUNG if c.get("lyrics") else (CHANGED, OVER) for c in todo}
    bad = [n for n, r in rows.items() if r["changed"] > limits[n][0] or r["over"] > limits[n][1]]
    print(f"{len(rows)} cases, {sum(r['frames'] for r in rows.values())} frames; in the worst frame {100 * max(r['changed'] for r in rows.values()):.2f} % "
          f"of the pixels differ and {100 * max(r['over'] for r in rows.values()):.3f} % by over 2 of 255; {time.perf_counter() - started:.0f} s")
    assert not bad, f"too far apart: {', '.join(bad)}"
    print("FRAME PARITY PASSED")


if __name__ == "__main__":
    main()
