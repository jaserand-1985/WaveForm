"""One song, start to finish (PLAN.md 6.3): analysis, render, encode, flash check, sidecar.

stviz/preview.py clip() is the same loop without the title, fades, flash check and cleanup.
"""
from __future__ import annotations

import json
import os
import subprocess
import sys
import time
from pathlib import Path

import numpy as np

from . import cover, encode
from .config import write_atomic
from .analyze import Features, drop_mix, whole_drops
from .encode import open_encoder
from .gl import ROOT, Engine, cover_px, hex_to_linear, song_gain, song_soft
from .overlay import title_alpha, title_card
from .preview import analysis, flash_rate, kept_drops, luminance_cells, thumb


def _ramp(length: float, x: float) -> float:
    """smoothstep(0, length, x); a length of 0 means no fade."""
    if length <= 0:
        return 1.0
    t = min(max(x / length, 0.0), 1.0)
    return t * t * (3 - 2 * t)


def prepare(song: Path, cfg: dict) -> Features:
    """Analyse first, so the caller can pick the look knowing whether the song has drops. The job's own settings (its
    drop list, drops on or off, trim), through the same analysis stills and the Drops timeline read (preview.analysis:
    once a song, at 60 frames a second, put on this quality's frames)."""
    q = cfg["quality"][cfg["video"]["quality"]]
    at = cfg.get("drops", {}).get(song.stem)
    return analysis(str(song), q["fps"], at, bool(cfg["timing"].get("drops", True)), bool(cfg["timing"]["trim_silence"]),
                    kept_drops(str(song), cfg, at))


class BrokenVideo(RuntimeError):
    """The graphics card's encoder stopped, or wrote a video that does not show what was rendered."""


def render_song(song: Path, out: Path, cfg: dict, f: Features, look, progress=None) -> dict:
    """Render f with look into out (an .mp4) plus out.look.json. progress(done, total) per frame.
    Writes to a .part file first: an interrupted render never leaves a half video behind.

    With [video] encoder = "gpu" the graphics card encodes, when one here can (encode.gpu_encoder), at the quality
    preset's gpu_qp. Its video is checked against the frames that were rendered; if the encoder stopped (AMD's driver
    crashed once while it was being measured, 2026-12-12, and not again on the same clip) or its video does not show
    what was rendered, the song is made again on the CPU, and stats["encoder_note"] says why."""
    gpu = encode.gpu_encoder() if cfg["video"].get("encoder") == "gpu" else None
    if cfg["video"].get("encoder") == "gpu" and gpu is None:
        print("warning: no graphics card encoder works on this computer: the CPU encodes", file=sys.stderr)
    if gpu is None:
        return _render(song, out, cfg, f, look, progress, None)
    try:
        return _render(song, out, cfg, f, look, progress, gpu)
    except BrokenVideo as e:
        print(f"warning: {song.stem}: {e}; made again on the CPU", file=sys.stderr, flush=True)
        stats = _render(song, out, cfg, f, look, progress, None)
        stats["encoder_note"] = f"The graphics card's video was not right ({e}): made again on the CPU."
        return stats


def _decodes_as_rendered(path: Path, lum: np.ndarray, fps: int, w: int, h: int) -> str | None:
    """None when the video shows what was rendered: at 12 moments spread over it (clear of the fades), the frame decoded
    from the file against the 16 x 9 luminance grid the flash check measured from the frame that was sent. Else what is
    wrong. Encoding moves a cell by a cd/m2 or two; a green or garbled picture by tens."""
    n = len(lum)
    worst = 0.0
    for i in sorted({int(n * (0.1 + 0.8 * k / 11)) for k in range(12)}):
        try:
            r = subprocess.run(["ffmpeg", "-v", "error", "-ss", f"{i / fps:.4f}", "-i", str(path), "-frames:v", "1", "-vf",
                                "scale=in_color_matrix=bt709:in_range=tv:flags=accurate_rnd+full_chroma_int,format=rgb24",
                                "-f", "rawvideo", "-"], capture_output=True, timeout=120)
        except (OSError, subprocess.TimeoutExpired) as e:
            return f"its frame {i} could not be read ({e})"
        if r.returncode != 0 or len(r.stdout) < w * h * 3:
            return f"its frame {i} could not be decoded"
        cells = luminance_cells(thumb(r.stdout[: w * h * 3], w, h))
        worst = max(worst, min(float(np.abs(cells - lum[j]).mean()) for j in (i - 1, i, i + 1) if 0 <= j < n))
    print(f"video check: the decoded frames are within {worst:.1f} cd/m2 of the rendered ones", file=sys.stderr)
    return None if worst < 12.0 else f"its picture differs from the rendered one by {worst:.0f} cd/m2"


def _render(song: Path, out: Path, cfg: dict, f: Features, look, progress, gpu) -> dict:
    """render_song() with one encoder: gpu (encode.gpu_encoder()'s answer) or None, the CPU."""
    q = cfg["quality"][cfg["video"]["quality"]]
    w, h, mode = q["width"], q["height"], cfg["title"]["show"]
    part, enc, t0 = out.with_suffix(".part.mp4"), None, time.time()
    lum = np.empty((f.n, 144), np.float32)                 # per-frame luminance grid for the flash check
    eng = Engine(w, h, q["samples"])
    try:                                                   # which GPU and driver made it: engine.log, for a crash elsewhere
        print(f"gpu: {eng.ctx.info['GL_RENDERER']} | {eng.ctx.info['GL_VERSION']} | {w}x{h} x{q['samples']}", file=sys.stderr, flush=True)
    except Exception:
        pass
    eng.song = song_gain(look.mood)                        # a calm song hits softer than an intense one, even in its drops
    eng.soft = song_soft(look.mood)                        # and its hits are drawn smoother
    try:
        art = cover.load(str(song))
        a, b = eng.load(look.main), (eng.load(look.drop) if look.drop else None)
        circle = eng.load(look.circle or "circle_none")            # the disc is always on
        eng.hit_soft = float(a.meta.get("hit_soft", 0.0))          # a world that wants its hits softer than the song's (emblem)
        circle_b = eng.load(look.drop_circle) if b and look.drop_circle and look.drop_circle != circle.id else None
        eng.ring_soft = float((b or a).meta.get("ring_soft", 0.0)) # or only the drop's ring (eclipse, skyline)
        eng.ring_hold = max(float(s.meta.get("ring_hold", 0.0)) for s in (a, b or a))      # a drop's row kept longer (cymatics' wave train)
        # The look's colours: from the cover, the channel's own or a named palette, or the song's own (the app's Colors)
        own = cover.tuning(look.appearance) if look.appearance else cover.song_tuning(cfg, song.stem)
        eng.react = cover.reacting(cfg.get("react"), own)          # the owner's multipliers on the house reactions, or the song's own
        eng.cover_fit, eng.vignette, eng.cover_light = cover.framing(own)  # how much of its cover a look spreads behind shows, its vignette, its light
        name, colors = cover.look_colors(art, look.palette, own)
        shown = colors if cover.recolored(own) or name in ("cover", "emblem") else None    # a named palette's backdrop: as before
        dress = lambda s: cover.dress(art, s.meta, name, cover_px(h, a, b), shown, str(cfg["look"].get("badge") or ""),
                                      tuned=cover.recolored(own), disc=(own or {}).get("badge"),
                                      equalizer=bool((own or {}).get("equalizer")), fit=eng.cover_fit,
                                      badge_recolor=bool(cfg["look"].get("badge_recolor", True)),     # Settings: the middle in the look's colours
                                      cover_recolor=bool(cfg["look"].get("cover_recolor", False)))
        back, disc = dress(a)
        eng.set_art(back)                                      # the cover's square, enlarged with firm edges (the channel look: its backdrop)
        if b and b.meta.get("disc_art") != a.meta.get("disc_art"):
            eng.set_drop_art(dress(b)[0])                      # the drop scene spreads the other of those two behind it
        eng.set_cover(disc)                                    # the cover in the disc (the channel look, or a badge the song picked: the badge)
        if mode != "off":
            eng.set_overlay(title_card(w, h, song.stem, cfg["title"]["artist"], cfg["title"]["font"]))
        mix = np.zeros(f.n, np.float32) if not b else whole_drops(f) if look.drop_circle else drop_mix(f, cfg["look"]["drop_scene_share"])
        pal = hex_to_linear(colors)
        # Lyrics, on every look, when the song has them (lyrics/<title>.lrc). On the Default looks the figure makes room
        # under them (gl applies the layout to those only). They were on the Default looks alone at first; the owner then
        # missed them on a world (Bokeh) and chose "every look".
        from . import timing
        if timing.wanted(cfg, song.stem):
            from . import lyrics
            lines = lyrics.load(ROOT, song.stem, f.duration)
            if lines:
                eng.lyrics = lyrics.Track(eng, lines, timing.style_for(cfg, song.stem), pal, cfg["title"]["font"],
                                          world=a.meta.get("disc_art") != "emblem")
                eng.layout = lyrics.LAYOUT if cfg["look"].get("lyrics_room", True) else (0.0, 1.0)   # Settings: Make room
        crf, qp = cfg["video"]["crf"], int(q.get("gpu_qp", 16))
        enc = open_encoder(str(part), w, h, f.fps, str(song), f.duration, crf=crf, preset=cfg["video"]["preset"], gpu=gpu, qp=qp)
        for i in range(f.n):
            t = i / f.fps
            fade = _ramp(cfg["timing"]["fade_in"], t) * _ramp(cfg["timing"]["fade_out"], f.duration - t)
            title = title_alpha(t, f.duration, mode) * (1.0 - eng.lyrics.presence(t) if eng.lyrics else 1.0)   # it gives way to lyrics
            frame = eng.frame(f, i, a, b, mix[i], pal=pal, seed=look.seed, fade=fade, overlay=title, circle=circle, circle_b=circle_b)
            lum[i] = luminance_cells(thumb(frame, w, h))
            try:
                enc.stdin.write(frame)
            except OSError:                                # BrokenPipeError, or on Windows "Invalid argument": ffmpeg has gone
                if gpu:
                    raise BrokenVideo(f"the {gpu[0]} encoder stopped at frame {i}") from None
                raise RuntimeError("ffmpeg stopped while encoding (disk full? see its message above)") from None
            if progress:
                progress(i + 1, f.n)
        enc.stdin.close()
        if enc.wait() != 0:
            if gpu:
                raise BrokenVideo(f"the {gpu[0]} encoder failed (exit code {enc.returncode & 0xFFFFFFFF:#x})")
            raise RuntimeError(f"ffmpeg failed with exit code {enc.returncode}")
        if gpu and (wrong := _decodes_as_rendered(part, lum, f.fps, w, h)):
            raise BrokenVideo(wrong)
        # the scenes were tuned on two songs; this covers every other song x scene x palette x seed
        flashes = flash_rate(lum, f.fps)
        elapsed = time.time() - t0
        stats = {"frames": f.n, "seconds": elapsed, "fps": f.n / elapsed, "drops": len(f.drops),
                 "flash": float(flashes.max()), "flash_over_s": float((flashes > 3).sum() / f.fps),
                 "encoder": encode.describe(gpu, crf, qp)}
        try:
            os.replace(part, out)
        except PermissionError:
            raise RuntimeError(f'could not overwrite "{out.name}": is it open in a video player?') from None
        side = out.with_suffix(".look.json")
        try:                                               # the song's raw mood measures (tools/replan_looks.py) survive a re-render
            keep = {k: v for k, v in json.loads(side.read_text(encoding="utf-8")).items() if k == "measures"}
        except (OSError, ValueError, AttributeError):
            keep = {}
        try:                                               # the song's look: never half a file after a crash
            write_atomic(side, json.dumps(
                {**keep, "main": look.main, "drop": look.drop, "circle": circle.id, "palette": look.palette, "colors": colors, "own_colors": own,
                 "seed": look.seed, "mood": look.mood,
                 "drops": [list(d) for d in f.drops], "duration": f.duration, "quality": cfg["video"]["quality"],
                 "encoder": stats["encoder"],
                 "flash": stats["flash"], "flash_over_s": stats["flash_over_s"], **look.asked()}))
        except OSError as e:                               # the video is made: a sidecar held open is a warning, not a failure
            print(f"warning: {side.name} was not written ({e}); looks.json still keeps the look", file=sys.stderr)
        return stats
    finally:
        if enc is not None and enc.poll() is None:
            enc.kill()
            enc.wait()
        if part.exists():
            part.unlink()
        eng.close()
