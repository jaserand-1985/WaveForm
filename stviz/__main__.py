"""StaticTrapeze Visualizer: pick songs, get YouTube-ready visualizer videos (PLAN.md 6.4).

    python -m stviz                          the simple runner (what "Make Videos.bat" starts): it asks which songs,
                                             which look, what to do with finished ones and which quality
    python -m stviz --all | --new | --songs "Sea of Glass,Unseen"
                    [--look random|default|VISUAL] [--quality draft|standard|high] [--force | --keep-look] [--pair-titles]

--look, for one song or many: random (each song gets the visual that fits it; the default), default (the
channel's own look: the emblem, the bars round it, the cover as a faint backdrop), or one visual by name
(ocean, eclipse, ...) for every song picked. With default or a name, songs that already have a video are
made again with that look.
"""
from __future__ import annotations

import argparse
import builtins
import ctypes
import difflib
import json
import random
import shutil
import subprocess
import sys
import time
import tomllib
import traceback
from dataclasses import dataclass
from pathlib import Path

from . import config
from .gl import ROOT, Engine, disc_spec, manifest, palettes
from .cover import load as load_cover
from .looks import Look, choose, keep, legacy, load_state, recall, remember, resolve, save_state, visuals
from .mood import measure, place
from .pipeline import prepare, render_song

EXTS = (".flac", ".m4a", ".mp3", ".mp4", ".wav")
STATE = ROOT / "state.json"
MB_PER_S = 4.5          # MiB of video per second of music at 2560x1440 60 fps (measured 3 to 4.5)


def parse_selection(text: str, n: int) -> list[int]:
    """"1,4,7-9" -> [0, 3, 6, 7, 8] (sorted, unique, 0-based); "a" -> all n. ValueError otherwise."""
    text = text.strip().lower()
    if text == "a":
        return list(range(n))
    picked = set()
    for part in text.split(","):
        first, dash, last = (s.strip() for s in part.partition("-"))
        if not first.isdigit() or (dash and not last.isdigit()):
            raise ValueError(f"not a number or range: {part.strip()!r}")
        a, b = int(first), int(last) if dash else int(first)
        if not 1 <= a <= b <= n:
            raise ValueError(f"out of range 1..{n}: {part.strip()!r}")
        picked.update(range(a - 1, b))
    return sorted(picked)


# ----------------------------------------------------------------------------------- helpers

def _fmt(s: float) -> str:
    m, s = divmod(int(round(s)), 60)
    h, m = divmod(m, 60)
    return f"{h}:{m:02d}:{s:02d}" if h else f"{m}:{s:02d}"


def _gb(b: float) -> str:
    return f"{b / 2**30:.1f} GB"


def _show(p: Path) -> str:
    try:
        return str(p.relative_to(ROOT))
    except ValueError:
        return str(p)


def _ask(prompt: str) -> str:
    try:
        return input(prompt).strip().lower()
    except EOFError:
        return "q"


def _awake(on: bool) -> None:
    """Keep Windows from sleeping while a batch runs (ES_CONTINUOUS | ES_SYSTEM_REQUIRED)."""
    if sys.platform == "win32":
        ctypes.windll.kernel32.SetThreadExecutionState(0x80000001 if on else 0x80000000)


def _duration(song: Path) -> float:
    r = subprocess.run(["ffprobe", "-v", "error", "-show_entries", "format=duration", "-of", "csv=p=0", str(song)],
                       capture_output=True, text=True)
    try:
        return float(r.stdout.strip())
    except ValueError:
        return 180.0


def _describe(look: Look) -> str:
    drop = f" -> {look.drop} on drops" if look.drop else ""
    circle = f" + ring {look.circle.removeprefix('circle_')}" if look.circle else ""
    pal = {"cover": "colors from the cover", "emblem": "the channel's own colors"}.get(look.palette, f"palette {look.palette}")
    mood = f" | song energy {look.mood[0]:.2f}, brightness {look.mood[1]:.2f}" if look.mood else ""
    return f"{look.main}{drop}{circle} | {pal} | seed {look.seed:.4f}{mood}"


def _saved_look(out: Path) -> Look | None:
    """The look a finished video was made with: its sidecar, or, when that is gone, what looks.json
    in the project folder remembers for the song. looks.keep() decides which parts of it still hold
    (a retired scene, renamed to start with "_", does not)."""
    try:
        d = json.loads(out.with_suffix(".look.json").read_text(encoding="utf-8"))
        return Look(d["main"], d.get("drop"), d.get("palette", "cover"), float(d["seed"]), d.get("circle"), d.get("mood"))
    except (OSError, ValueError, KeyError, TypeError):
        return recall(out.stem)


def _video_name(base: Path, look: Look) -> Path:
    """Where a song's new video goes: its own name (base), or, when a video is there already, that name with the new
    look's appended, "Song (Opal).mp4", then "Song (Opal 2).mp4": making a song again never writes over a video (the
    owner, 2026-12-11). The video under the song's own name stays the song's: its look is the one the app shows."""
    if not base.exists():
        return base
    title = str(manifest().get(look.main, {}).get("title") or look.main)
    name = "".join(c for c in title if c not in '<>:"/\\|?*').strip() or "again"
    for n in range(1, 10000):
        out = base.with_name(f"{base.stem} ({name}{'' if n == 1 else f' {n}'}).mp4")
        if not out.exists():
            return out
    raise RuntimeError(f"no free name for another video of {base.stem}")


def _progress():
    t0, last = [0.0], [0.0]

    def show(done: int, total: int) -> None:
        now = time.time()
        if done == 1:                                             # clock starts after engine setup and frame 1
            t0[0] = last[0] = now
            return
        if done < total and now - last[0] < 0.25:                 # the console is slow; 4 updates a second
            return
        last[0] = now
        fps = (done - 1) / max(now - t0[0], 1e-6)
        full = 20 * done // total
        sys.stdout.write(f"\r      {'█' * full}{'░' * (20 - full)} {100 * done // total:3d}%  {fps:4.0f} fps"
                         f"   ETA {_fmt((total - done) / fps)}   ")
        sys.stdout.flush()
    return show


# ------------------------------------------------------------------------------------ checks

def _preflight(cfg: dict, songs_dir: Path | None, quality: str, songs_elsewhere: bool = False) -> list[str]:
    """Everything that would otherwise fail later with a traceback, in plain words. songs_elsewhere: there are songs
    added from other folders (the app), so a songs folder that does not exist is no problem."""
    bad = []
    for tool in ("ffmpeg", "ffprobe"):
        if not shutil.which(tool):
            bad.append(f"{tool} was not found. Install ffmpeg (for example: winget install Gyan.FFmpeg), "
                       "then open a new window.")
    if songs_dir is None:                                                  # no folder: only songs added in the app
        if not songs_elsewhere:
            bad.append("No songs folder is set. Set songs_dir in config.toml, or add songs in the app.")
    elif not songs_dir.is_dir():
        if not songs_elsewhere:
            bad.append(f"The songs folder does not exist: {songs_dir}\n   Set songs_dir in config.toml.")
    elif config.inside(ROOT / cfg["output_dir"], songs_dir):              # a video named like its song would replace it
        bad.append("The videos folder is the songs folder or inside it, and the songs folder is only read. "
                   "Choose another videos folder (output_dir).")
    try:                                                                   # every song's look: never rendered over blind
        from .looks import LOOKS
        if LOOKS.is_file() and not isinstance(json.loads(LOOKS.read_text(encoding="utf-8")), dict):
            raise ValueError("it is not a table of looks")
    except (OSError, ValueError) as e:
        bad.append(f"{LOOKS} could not be read ({e}). It holds every song's look: fix it, or close what holds it.")
    if quality not in cfg["quality"]:
        bad.append(f'Unknown quality "{quality}". Choose one of: {", ".join(cfg["quality"])}.')
    man = manifest()
    unknown = [s for s in cfg["look"]["scenes"] if s not in man]
    unknown += [p for p in cfg["look"]["palettes"] if p not in palettes()]
    unknown += [s for s in cfg["look"].get("pin", {}).values() if s not in man]
    for sid, meta in man.items():
        try:
            disc_spec(meta)
        except ValueError as e:
            bad.append(f"Scene meta: {e}")
    if unknown:
        bad.append(f"config.toml [look] names scenes or palettes that do not exist: {', '.join(unknown)}")
    if cfg["look"].get("emblem_colors", "cover") not in ("cover", "emblem"):
        bad.append(f'config.toml [look] emblem_colors must be "cover" or "emblem", not "{cfg["look"]["emblem_colors"]}"')
    if cfg["look"]["palette_source"] not in ("cover", "random"):
        bad.append(f'config.toml [look] palette_source must be "cover" or "random", not "{cfg["look"]["palette_source"]}"')
    try:
        Engine(64, 36, 1).close()
    except Exception as e:
        bad.append("Could not start OpenGL 3.3 on the graphics card. This happens over Remote Desktop or "
                   f"with a missing graphics driver.\n   Details: {e}")
    return bad


# ------------------------------------------------------------------------------- the runner

@dataclass
class Job:
    """What one run renders. The same thing whether it was asked for step by step (ask: what a double
    click on "Make Videos.bat" starts), on the command line (from_args: automation), or one day in
    a window: a front end only has to fill this in and hand it to run()."""
    songs: list             # the song files picked
    look: str | None        # a visual asked for, by scene id; None: each song gets the one that fits it
    redo: str               # songs that already have a video: "skip", "new" (again, with a new look) or "keep" (again, as they are)
    quality: str            # a key of config.toml [quality]


def _list_songs(songs: list[Path], done: set, songs_dir: Path, out_dir: Path) -> None:
    print("StaticTrapeze Visualizer")
    print(f"Songs:   {songs_dir}   ({len(songs)} found, {len(done)} already rendered)")
    print(f"Output:  {out_dir}\n")
    rows = (len(songs) + 1) // 2 if len(songs) > 20 else len(songs)    # two columns: 38 songs fit one screen
    cell = lambda i: f"{i + 1:4d}  {songs[i].stem[:32]:<32s} {'[done]' if songs[i] in done else '':6s}"
    for r in range(rows):
        print("   ".join(cell(i) for i in (r, r + rows) if i < len(songs)).rstrip())


def _ask_songs(songs: list[Path], done: set) -> list[Path] | None:
    """Question 1: which songs. None: quit."""
    while True:
        ans = _ask("\n1. Songs     numbers and ranges (3   or   1,4,7-9)     a = all     n = new only     q = quit\n> ")
        if ans == "q":
            return None
        if ans == "n":
            new = [s for s in songs if s not in done]
            if new:
                return new
            print("  Every song already has a video.")
            continue
        try:
            return [songs[i] for i in parse_selection(ans, len(songs))]
        except ValueError as e:
            print(f"  {e}")


def _ask_look(cfg: dict, n: int) -> str | None:
    """Question 2: which look. Enter = random. Returns a scene id, or None for random."""
    man = manifest()
    names = [v for v in visuals(man) if v != cfg["look"].get("default", "emblem")]
    old = legacy(man)
    own = [v for v in names if "optin" in man[v]["roles"]]
    print(f"\n2. Look      for {'this song' if n == 1 else f'these {n} songs'}")
    print("   Enter = random    each song gets the visual that fits it")
    print("   d     = default   the channel look: the emblem, bars round it, the cover behind")
    if "default_v2" in own:
        print("   d2    = default_v2   the same with the spikes ring")
    if "default_v3" in own:
        print("   d3    = default_v3   the round spectrum with the particle field")
    print("   or one visual by name:  " + "  ".join(v for v in names if v not in old and v not in own))
    if old:
        print("   legacy:  " + "  ".join(old))
    while True:
        ans = _ask("> ")
        try:
            return resolve(ans, cfg)
        except ValueError as e:
            near = difflib.get_close_matches(ans, names, n=3)
            print(f"  {e}" if not near else f'  No visual called "{ans}". Did you mean: {", ".join(near)}?')


def _ask_redo(n_old: int, n: int, look: str | None) -> str:
    """Question 3, only when some of the songs picked already have a video: skip them or make them again."""
    which = "It already has a video." if n == n_old == 1 else f"{n_old} of these already have a video."
    print(f"\n3. Done      {which} Made again, a new video goes beside it, the look in its name.")
    if look:                                            # a look was asked for: again means with that look
        return "skip" if _ask(f"   Enter = make again as {look}     s = skip\n> ") == "s" else "new"
    ans = _ask("   Enter = skip     r = make again with a new look     k = make again, keep the look\n> ")
    return {"r": "new", "k": "keep"}.get(ans, "skip")


def _ask_quality(cfg: dict) -> str:
    """Question 4: the quality. Enter = the one in config.toml [video]."""
    cur, table = cfg["video"]["quality"], cfg["quality"]
    keys = {name: name[0] for name in table}
    if len(set(keys.values())) < len(keys):             # two presets with the same first letter: type the name
        keys = {name: name for name in table}
    print("\n4. Quality")
    for name, q in table.items():
        key = "Enter" if name == cur else keys[name]
        print(f"   {key:5s} = {name:9s} {q['width']}x{q['height']}, {q['fps']} fps" + ("   (a quick check)" if name == "draft" else ""))
    while True:
        ans = _ask("> ")
        if ans == "":
            return cur
        hit = [name for name in table if ans in (name, keys[name])]
        if hit:
            return hit[0]
        print(f"  Enter, or one of: {', '.join(keys.values())}")


def ask(cfg: dict, songs: list[Path], done: set, songs_dir: Path, out_dir: Path) -> Job | None:
    """The simple runner: pick the songs, the look, what to do with finished ones and the quality,
    each with Enter for the usual answer. Nothing to remember and no parameters. None: quit."""
    _list_songs(songs, done, songs_dir, out_dir)
    sel = _ask_songs(songs, done)
    if sel is None:
        return None
    look = _ask_look(cfg, len(sel))
    old = [s for s in sel if s in done]
    redo = _ask_redo(len(old), len(sel), look) if old else "skip"
    if redo == "skip" and len(old) == len(sel):
        print("\nNothing to render: " + ("it already has a video." if len(sel) == 1 else "they all have a video already."))
        return None
    return Job(sel, look, redo, _ask_quality(cfg))


def from_args(a, cfg: dict, songs: list[Path], done: set) -> Job:
    """The same choices from command line parameters, for automation. ValueError says what is wrong."""
    want = resolve(a.look, cfg)
    if want and a.keep_look:
        raise ValueError("--keep-look keeps each song's saved look; --look asks for another. Use one of them.")
    if a.all:
        sel = songs
    elif a.new:
        sel = [s for s in songs if s not in done]
    else:
        by_name, sel = {s.stem.lower(): s for s in songs}, []
        for name in (n.strip() for n in a.songs.split(",")):
            s = by_name.get(name.lower())
            if s is None:
                near = difflib.get_close_matches(name.lower(), by_name, n=3)
                raise ValueError(f'No song called "{name}".' + (f" Did you mean: {', '.join(by_name[c].stem for c in near)}?" if near else ""))
            if s not in sel:
                sel.append(s)
    redo = "new" if a.force or want else "keep" if a.keep_look else "skip"     # asking for a look makes finished songs again
    return Job(sel, want, redo, cfg["video"]["quality"])


def _events(tell, index: int):
    """A progress callback for render_song that reports to a front end: at most four events a second."""
    t0, last = [0.0], [0.0]

    def show(done: int, total: int) -> None:
        now = time.time()
        if done == 1:
            t0[0] = last[0] = now
            return
        if done < total and now - last[0] < 0.25:
            return
        last[0] = now
        fps = (done - 1) / max(now - t0[0], 1e-6)
        tell({"event": "progress", "index": index, "frame": done, "frames": total, "fps": round(fps, 1),
              "eta_s": round((total - done) / max(fps, 1e-6), 1)})
    return show


def run(job: Job, cfg: dict, out_dir: Path, done: set, confirm: bool = False, emit=None) -> int:
    """Render a job. confirm: show what is about to happen and wait for Enter (the simple runner).
    emit: a front end's ear. Given a function, run() says nothing on the console and hands it one dict
    per thing that happens instead (stviz/api.py documents them; docs/UI_PLAN.md is the contract)."""
    tell = emit or (lambda e: None)
    print = (lambda *a, **k: None) if emit else builtins.print           # noqa: A001  (every line below says it to the console or not at all)
    cfg["video"]["quality"] = job.quality
    q, want = cfg["quality"][job.quality], job.look
    known = {s for s in job.songs if s in done or recall(s.stem)}      # has a look to keep, even if its video is gone
    todo = [s for s in job.songs if job.redo != "skip" or s not in done]
    skipped = len(job.songs) - len(todo)
    if not todo:
        print("\nNothing to render." + (f" {skipped} already done." if skipped else ""))
        tell({"event": "end", "rendered": 0, "skipped": skipped, "failed": 0, "checks": 0, "seconds": 0.0})
        return 0

    out_dir.mkdir(parents=True, exist_ok=True)
    scale = (q["width"] * q["height"] * q["fps"] / (2560 * 1440 * 60)) ** 0.6   # bitrate grows slower than pixels
    if cfg["video"].get("encoder") == "gpu":
        scale *= q.get("gpu_size", 1.0)                       # the graphics card's videos are bigger at the same quality
    need = sum(_duration(s) for s in todo) * MB_PER_S * 2**20 * scale
    free = shutil.disk_usage(out_dir).free
    what = ("their saved looks" if job.redo == "keep" else "random look") if not want else "the channel look" if want == cfg["look"].get("default", "emblem") else f"look {want}"
    print(f"\n{len(todo)} to render, {what}, {job.quality} quality: about {_gb(need)} needed, {_gb(free)} free on {out_dir.anchor}")
    tell({"event": "plan", "songs": [s.stem for s in todo], "skipped": skipped, "quality": job.quality,
          "need_bytes": int(need), "free_bytes": int(free), "output_dir": str(out_dir)})
    if need > free:
        print("Warning: that may not fit. Free some space, choose fewer songs or a lower quality.")
        if confirm and _ask("Continue anyway? (y/N) ") != "y":
            return 0
    elif confirm and _ask("Enter = start     q = cancel\n> ") == "q":
        return 0

    rng, state = random.Random(), load_state(STATE)
    rendered = failed = checks = 0
    t_all = time.time()
    _awake(True)
    try:
        for k, song in enumerate(todo, 1):
            print(f"\n[{k}/{len(todo)}] {song.stem}")
            tell({"event": "song", "index": k, "of": len(todo), "title": song.stem})
            base = out_dir / (song.stem + ".mp4")
            try:
                base.with_suffix(".part.mp4").unlink(missing_ok=True)        # what a render that was killed left behind
                f = prepare(song, cfg)
                # A song keeps its look when asked to, and when its video is simply gone (it is made again as it was)
                keeps = want is None and song in known and (job.redo == "keep" or (job.redo == "skip" and song not in done))
                saved = _saved_look(base) if keeps else None
                mood = lambda: place(measure(f, load_cover(str(song))))
                if saved is None:
                    if keeps:
                        print("      no usable saved look: picking a new one")
                    look = choose(song.stem, bool(f.drops), cfg, state, rng, mood=mood(), want=want)
                else:                                                # same scene and seed, today's settings for the rest
                    look = keep(saved, song.stem, bool(f.drops), cfg, state, rng, mood=saved.mood or mood())
                    if look.main != saved.main:
                        print(f"      saved scene {saved.main} is retired or pinned elsewhere: picked again")
                    elif look.circle != saved.circle:
                        print(f"      saved ring {saved.circle} does not suit {look.main} any more: picked again")
                save_state(STATE, state)
                out = _video_name(base, look)                              # a video there already: a new one beside it
                if out != base:
                    out.with_suffix(".part.mp4").unlink(missing_ok=True)
                    print(f"      {base.name} is there already: this one is {out.name}")
                print(f"      look: {_describe(look)}")
                tell({"event": "look", "index": k, "title": song.stem, "out": str(out), "text": _describe(look), "drops": f.drops, "rings": f.rings,
                      "seconds": f.duration, "look": {"main": look.main, "drop": look.drop, "circle": look.circle,
                                                      "palette": look.palette, "seed": look.seed, "mood": look.mood}})
                from . import timing                                          # lyrics show on every look
                say = lambda x, k=k, t=song.stem: tell({"event": "lyrics", "index": k, "title": t, "frac": round(x, 3)})
                note = timing.prepare(ROOT, song, cfg, f.duration, say if emit else lambda x: print(f"\r      timing the lyrics {x:4.0%}", end=""))
                if note:
                    print(f"\r      {note}")
                stats = render_song(song, out, cfg, f, look, progress=_events(tell, k) if emit else _progress())
                try:
                    remember(look, song.stem)
                except (OSError, ValueError) as e:                   # the video is made: say so, and warn about the record
                    print(f"warning: the look of {song.stem} was not kept in looks.json: {e}", file=sys.stderr)
                tell({"event": "done", "index": k, "title": song.stem, "path": str(out), "seconds": round(stats["seconds"], 1),
                      "mb": round(out.stat().st_size / 2**20, 1), "flash": round(float(stats["flash"]), 2),
                      "flash_over_s": round(float(stats["flash_over_s"]), 1), "encoder": stats.get("encoder"),
                      "encoder_note": stats.get("encoder_note")})
                print(f"\r{' ' * 72}\r      done in {_fmt(stats['seconds'])} -> {_show(out)} "
                      f"({out.stat().st_size / 2**20:.0f} MB, {stats.get('encoder', 'x264')})")
                if stats.get("encoder_note"):
                    print(f"      {stats['encoder_note']}")
                if stats["flash_over_s"] > 0:
                    checks += 1
                    print(f"      flashing: up to {stats['flash']:.1f} per second for {stats['flash_over_s']:.1f} s "
                          "(limit 3). Make it again with a new look (pick the song again, then r) if you want it calmer.")
                rendered += 1
            except Exception as e:
                failed += 1
                print(f"\n      FAILED: {e}")
                # ffmpeg refusing the song's file shows as its whole command line: say it in words (the log keeps it all).
                why = (f"ffmpeg could not read {song.name}. Is the file whole and playable?"
                       if isinstance(e, subprocess.CalledProcessError) and "ffmpeg" in str(e.cmd) else str(e))
                tell({"event": "failed", "index": k, "title": song.stem, "message": why})
                with open(out_dir / "_errors.log", "a", encoding="utf-8") as log:
                    log.write(f"{time.strftime('%Y-%m-%d %H:%M:%S')}  {song.name}\n{traceback.format_exc()}\n")
    except KeyboardInterrupt:
        print("\n\nStopped (Ctrl+C). The song in progress was not saved.")
        tell({"event": "stopped"})
    finally:
        _awake(False)

    print(f"\nRendered {rendered}, skipped {skipped}, failed {failed}"
          + (f", {checks} to check for flashing" if checks else "") + f". Total time {_fmt(time.time() - t_all)}.")
    if failed:
        print(f"Errors are logged in {out_dir / '_errors.log'}")
    tell({"event": "end", "rendered": rendered, "skipped": skipped, "failed": failed, "checks": checks,
          "seconds": round(time.time() - t_all, 1)})
    return 1 if failed else 0


# -------------------------------------------------------------------------------------- main

def main(argv=None) -> int:
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")    # the bar's block characters on any console
    ap = argparse.ArgumentParser(prog="python -m stviz", description="Render music visualizer videos. Without parameters: "
                                 "the simple runner, which asks for everything. The parameters are for automation.")
    pick = ap.add_mutually_exclusive_group()
    pick.add_argument("--all", action="store_true", help="every song")
    pick.add_argument("--new", action="store_true", help="only songs that have no video yet")
    pick.add_argument("--songs", help='comma-separated titles, e.g. "Sea of Glass,Unseen"')
    ap.add_argument("--quality", help="draft, standard or high (default: config.toml)")
    ap.add_argument("--pair-titles", action="store_true",
                    help="let title words pick the scene (a song called \"Sea ...\" gets the ocean); config.toml title_pairing")
    ap.add_argument("--look", default=None, metavar="random|default|VISUAL",
                    help="random: the visual that fits each song (the default). default: the channel's own look. "
                         "Or one visual by name for every song picked; finished songs are made again with it")
    ap.add_argument("--no-drops", action="store_true", help="no drop finding: no ring, flash or build (config.toml [timing] drops)")
    redo = ap.add_mutually_exclusive_group()
    redo.add_argument("--force", action="store_true", help="re-render finished songs with a new look")
    redo.add_argument("--keep-look", action="store_true", help="re-render finished songs with their saved look")
    a = ap.parse_args(argv)

    try:
        cfg = config.load()                                       # config.toml, then user.json
    except (OSError, ValueError) as e:                            # ValueError: a TOML or JSON syntax error
        print(f"Could not read the settings (config.toml, user.json): {e}")
        return 1
    if a.no_drops:
        cfg["timing"]["drops"] = False
    if a.quality:
        cfg["video"]["quality"] = a.quality
    if a.pair_titles:
        cfg["look"]["title_pairing"] = True
    songs_dir, out_dir = (Path(cfg["songs_dir"]) if cfg["songs_dir"] else None), ROOT / cfg["output_dir"]   # an absolute output_dir wins

    bad = _preflight(cfg, songs_dir, cfg["video"]["quality"])
    songs = sorted((p for p in songs_dir.iterdir() if p.is_file() and p.suffix.lower() in EXTS),
                   key=lambda p: p.name.lower()) if songs_dir and songs_dir.is_dir() else []
    if not bad and not songs:
        bad.append(f"No songs ({' '.join(EXTS)}) in {songs_dir}")
    if bad:
        print("Cannot start:\n")
        for b in bad:
            print(f" - {b}")
        return 1
    done = {s for s in songs if (out_dir / (s.stem + ".mp4")).exists()}

    simple = not (a.all or a.new or a.songs)              # no songs named on the command line: ask for everything
    if simple:
        job = ask(cfg, songs, done, songs_dir, out_dir)
        if job is None:
            return 0
    else:
        try:
            job = from_args(a, cfg, songs, done)
        except ValueError as e:
            print(e)
            return 1
    return run(job, cfg, out_dir, done, confirm=simple)


if __name__ == "__main__":
    sys.exit(main())
