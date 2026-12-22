"""The engine as a program another program drives: JSON in, JSON out. This is what the desktop app talks to
(docs/UI_PLAN.md is the contract; a change here is a change there).

    python -m stviz.api info                        one JSON object: songs (with their length), visuals, qualities, estimates,
                                                    settings, problems
    python -m stviz.api render   < job.json         render a job: one JSON object per line as things happen
    python -m stviz.api still    < request.json     one picture of a visual on a song (for the app's gallery)
    python -m stviz.api stills   < requests         still requests for one song, one a line, in one process (the app's lane)
    python -m stviz.api covers   < request.json     every song's cover as a small JPEG (for the app's song list)
    python -m stviz.api settings < settings.json    save the app's settings to user.json; prints what is now in force
    python -m stviz.api timeline < request.json     one song for the drop timeline: loudness, hard hits, drops found and pinned
    python -m stviz.api drops    < request.json     save one song's drops by ear (user.json [drops]), or remove them
    python -m stviz.api audio    < request.json     a stretch of a song as a WAV file, to listen to round a drop
    python -m stviz.api colors   < request.json     one song's colours to start from, and its own (user.json [colors]); or save them
    python -m stviz.api encoders < request.json     the graphics card encoder a render here would use ({"gpu": ...} or null)

Everything goes to stdout as UTF-8 JSON, one object per line, flushed at once. Nothing else is ever written
there (the engine's own console text is swallowed), so a reader can parse every line. stderr carries Python
tracebacks only: something to log, never to parse. Exit code 0: done. 1: it could not start or a song failed
(the objects say which). 2: the request itself was wrong (one {"event": "error", "message": ...} says why).

A job (render):
    {"songs": ["Sea of Glass", "Unseen"] | "all" | "new",     which songs, by title; "new" = those with no video yet
     "look": "random" | "default" | "<visual id>",            optional, default "random"
     "drop_look": "<visual id>",                              optional, with a "look": the one every drop switches to
     "colors": {...},                                         optional, with a "look": colours, framing and reactions in place
                                                               of the song's own (user.json [colors], the same shape)
     "redo": "skip" | "new" | "keep",                         songs that have a video: leave, again with a new look, again as they are
                                                               (a new video beside the old: "Song (Opal).mp4", never over it)
     "quality": "draft" | "standard" | "high",                optional, default: the settings'
     "settings": {...}}                                       optional: this run only, same shape as config.toml / user.json

Events (render), in order: plan, then per song: song, look, progress..., done | failed; and end, always last.
To stop a render, kill the process and its children (ffmpeg): the unfinished video is a .part.mp4 that the next
render of that song deletes. The settings that can be changed are SETTINGS below; the rest of config.toml is the
engine's and stays in that file.
"""
from __future__ import annotations

import contextlib
import io
import json
import math
import os
import sys
from pathlib import Path
from types import SimpleNamespace

from . import config

API = 1

# What a front end may set (user.json, and a job's "settings"): key path -> (type, check). Everything else in
# config.toml is left to that file: the drop list, the pins, the quality tables.
SETTINGS = {
    ("songs_dir",): (str, None),
    ("output_dir",): (str, None),
    ("added_songs",): (list, None),                          # song files from anywhere, only read (dropped on the app)
    ("video", "quality"): (str, None),
    ("video", "encoder"): (str, ("cpu", "gpu")),              # "gpu": the graphics card encodes, when one here can
    ("timing", "drops"): (bool, None),                       # false: no drop finding (no ring, no flash, no build-up)
    ("timing", "fade_in"): (float, (0.0, 10.0)),
    ("timing", "fade_out"): (float, (0.0, 10.0)),
    ("timing", "trim_silence"): (bool, None),
    ("react", "camera"): (float, (0.0, 2.0)),                # the zoom on kicks and on a drop
    ("react", "kick_light"): (float, (0.0, 2.0)),            # how much brighter a kick makes the picture
    ("react", "flash"): (float, (0.0, 2.0)),                 # the flash when a drop lands
    ("look", "default"): (str, None),
    ("look", "emblem_colors"): (str, ("cover", "emblem")),
    ("look", "badge"): (str, None),                          # a picture of one's own in the Default looks' disc; "": WaveForm's
    ("look", "badge_recolor"): (bool, None),                 # a badge in each look's colours (false: its own, everywhere)
    ("look", "cover_recolor"): (bool, None),                 # the cover in the middle in each look's colours (false: as it is)
    ("look", "circle"): (bool, None),
    ("look", "rings"): (dict, None),                         # {visual id: ring style}: the ring that look is made with;
                                                             # a look not in it gets the one that suits each song
    ("look", "lyrics"): (bool, None),                        # lyrics in the video, when a song has them
    ("look", "lyrics_style"): (str, ("karaoke", "highlight", "rise", "cinema")),
    ("look", "lyrics_room"): (bool, None),                   # the figure moves up a little in a song with lyrics
    ("look", "title_pairing"): (bool, None),
    ("title", "show"): (str, ("intro", "always", "off")),
    ("title", "artist"): (str, None),
}

_out = sys.stdout


def say(obj: dict) -> None:
    _out.write(json.dumps(obj, ensure_ascii=False) + "\n")
    _out.flush()


@contextlib.contextmanager
def quiet():
    """The engine prints for people. While a front end listens, none of that may reach stdout."""
    keep, sys.stdout = sys.stdout, io.StringIO()
    try:
        yield
    finally:
        sys.stdout = keep


def clean(given: dict) -> dict:
    """given, reduced to what SETTINGS allows, values checked. ValueError names the first thing that is wrong."""
    out: dict = {}

    def walk(d, path):
        if not isinstance(d, dict):
            raise ValueError(f'"{".".join(path)}" must be a table')
        for k, v in d.items():
            p = path + (k,)
            if p in SETTINGS:
                typ, check = SETTINGS[p]
                if typ is float and isinstance(v, (int, float)) and not isinstance(v, bool):
                    v = float(v)
                if typ is list and not (isinstance(v, list) and all(isinstance(x, str) for x in v)):
                    raise ValueError(f'"{".".join(p)}" must be a list of file paths')
                if typ is dict and not (isinstance(v, dict) and all(isinstance(x, str) for x in v.values())):
                    raise ValueError(f'"{".".join(p)}" must be a table of look: ring style')
                if not isinstance(v, typ) or (typ is not bool and isinstance(v, bool)):
                    raise ValueError(f'"{".".join(p)}" must be {"a number" if typ is float else "true or false" if typ is bool else "text"}')
                if isinstance(check, tuple) and typ is float and not check[0] <= v <= check[1]:
                    raise ValueError(f'"{".".join(p)}" must be between {check[0]} and {check[1]}')
                if isinstance(check, tuple) and typ is str and v not in check:
                    raise ValueError(f'"{".".join(p)}" must be one of: {", ".join(check)}')
                node = out
                for part in p[:-1]:
                    node = node.setdefault(part, {})
                node[k] = v
            elif isinstance(v, dict) and any(s[:len(p)] == p for s in SETTINGS):
                walk(v, p)
            else:
                raise ValueError(f'"{".".join(p)}" is not a setting a front end may change')
    walk(given, ())
    return out


def _settings(cfg: dict) -> dict:
    """The values of SETTINGS as they are in force."""
    out: dict = {}
    for p in SETTINGS:
        node, src = out, cfg
        try:
            for part in p[:-1]:
                src = src[part]
                node = node.setdefault(part, {})
            node[p[-1]] = src[p[-1]]
        except KeyError:
            pass
    return out


def _world(cfg: dict):
    """(songs folder or None, videos folder, the songs, the ones with a video). Light on purpose: the quick commands
    (audio, drops) find their song through it, and importing the renderer (numpy, OpenGL) took them half a second."""
    EXTS = config.EXTS
    # songs_dir "" is no folder at all (the app's Clear): only the songs added from elsewhere are listed.
    songs_dir, out_dir = (Path(cfg["songs_dir"]) if cfg["songs_dir"] else None), config.ROOT / cfg["output_dir"]
    songs = [p for p in songs_dir.iterdir() if p.is_file() and p.suffix.lower() in EXTS] if songs_dir and songs_dir.is_dir() else []
    # Songs added from anywhere (dropped on the app), only read like the folder's. A title the folder has already
    # stays the folder's; a file in the videos folder is left out (its video would be written over it).
    have = {s.stem.lower() for s in songs}
    for name in cfg.get("added_songs") or []:
        p = Path(os.path.expanduser(str(name)))
        if p.is_file() and p.suffix.lower() in EXTS and p.stem.lower() not in have and not config.inside(p, out_dir):
            songs.append(p)
            have.add(p.stem.lower())
    songs.sort(key=lambda p: p.name.lower())
    done = config.made(out_dir, songs)                               # {song: its video}: the song's own, or another of it
    return songs_dir, out_dir, songs, done


def _has_added(songs: list, songs_dir: Path | None) -> bool:
    """Some songs come from elsewhere (added_songs), or no folder is set at all (the app's Clear): then a songs folder
    that does not exist, or none, is no problem."""
    return songs_dir is None or any(s.parent != songs_dir for s in songs)


def _tag_lyrics(songs: list) -> dict:
    """Which songs hold lyrics in their tags, cached in .cache/lyric_tags.json like the durations."""
    from . import timing
    return _per_song("lyric_tags.json", songs, lambda s: bool(timing.tag_text(s)))


def _durations(songs: list) -> dict:
    """Each song's length in seconds, cached in .cache/durations.json by path, size and modified time (ffprobe
    costs about 40 ms a song, and info runs at every start of the app)."""
    from .encode import duration
    return _per_song("durations.json", songs, lambda s: round(duration(s), 2))


def _per_song(name: str, songs: list, probe) -> dict:
    """{song: probe(song)}, kept in .cache/<name> by path, size and modified time: only a song new or changed since is
    probed (ffprobe), a few at a time (a first start probes 40 songs twice: 5 s one by one). One look at each file: a
    song copied in meanwhile changes nothing here."""
    from concurrent.futures import ThreadPoolExecutor
    path = config.ROOT / ".cache" / name
    try:
        old = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, ValueError):
        old = {}
    keys = {}
    for s in songs:
        st = s.stat()
        keys[s] = f"{s}|{st.st_size}|{int(st.st_mtime)}"
    todo = [s for s in songs if keys[s] not in old]
    with ThreadPoolExecutor(max_workers=max(1, min(6, os.cpu_count() or 1))) as pool:
        found = dict(zip(todo, pool.map(probe, todo)))
    new = {keys[s]: old[keys[s]] if s not in found else found[s] for s in songs}
    if new != old:
        try:
            config.write_atomic(path, json.dumps(new))
        except OSError:                                              # a folder that is not writable: no cache, same answer
            pass
    return {s: new[keys[s]] for s in songs}


def checks() -> list[str]:
    """What must hold before anything is published, one sentence each; [] when all is well. No GPU and no songs needed:
    every scene's meta (gl.check_scenes), and config.toml's own quality and default look exist (an installed copy gets
    this config.toml, and with an unknown one no setting could be saved)."""
    from . import gl, looks
    bad = gl.check_scenes()
    cfg = config.load(user=False)
    if cfg["video"]["quality"] not in cfg["quality"]:
        bad.append(f'config.toml: [video] quality "{cfg["video"]["quality"]}" is not one of [quality]: {", ".join(cfg["quality"])}')
    if cfg["look"].get("default", "emblem") not in looks.visuals():
        bad.append(f'config.toml: [look] default "{cfg["look"].get("default")}" is not a visual')
    for name, q in cfg["quality"].items():                          # the graphics card's quantizer, measured per preset
        if not (isinstance(q.get("gpu_qp"), int) and 0 <= q["gpu_qp"] <= 51 and isinstance(q.get("gpu_size"), (int, float)) and q["gpu_size"] > 0):
            bad.append(f"config.toml: [quality.{name}] needs gpu_qp (0..51) and gpu_size (its videos' size against x264's)")
    return bad


# Rough cost of a song per second of music, by quality, for the app's "about 1.6 GB, 14 min" before a render:
# render seconds (high: a 3-minute song takes 4 to 7 minutes; draft about a minute) and MiB of video.
RENDER_X = {"draft": 0.35, "standard": 1.0, "high": 1.9, "4k": 3.8}   # 4k: 1.8-2.2x high's time (measured 2026-12-11)


def info() -> int:
    from . import gl, looks
    from .__main__ import MB_PER_S, _preflight as preflight, _saved_look as saved_look
    cfg = config.load()
    songs_dir, out_dir, songs, done = _world(cfg)
    try:
        secs = _durations(songs) if songs else {}
        tagged = _tag_lyrics(songs) if songs else {}
    except OSError:                                                  # no ffprobe: the preflight below says so in words
        secs, tagged = {}, {}
    from . import lyrics as lyr, timing
    with quiet():
        problems = preflight(cfg, songs_dir, cfg["video"]["quality"], _has_added(songs, songs_dir))
    if not problems and not songs and songs_dir:                     # no folder and no songs: an empty list, not a problem
        problems.append(f"No songs in {songs_dir}")
    man, default = gl.manifest(), cfg["look"].get("default", "emblem")
    visuals = []
    for vid in looks.visuals(man):
        m = man[vid]
        roles = m["roles"]
        kind = ("default" if vid == default else "channel" if "optin" in roles else "legacy" if "legacy" in roles
                else "world" if "main" in roles else "pick")             # pick: new, not chosen by "Fits each song" yet
        visuals.append({"id": vid, "title": m.get("title", vid), "kind": kind, "family": m.get("family", ""),
                        "rings": gl.disc_spec(m)[1], "energy": m.get("energy", 2), "emblem": m.get("disc_art") == "emblem",
                        "backdrop": bool(m.get("backdrop"))})                # spreads the cover behind it: a song's own fit shows
    order = {"default": 0, "channel": 1, "world": 2, "pick": 3, "legacy": 4}
    visuals.sort(key=lambda v: (order[v["kind"]], v["id"]))
    rows = []
    for s in songs:
        out = done.get(s) or out_dir / (s.stem + ".mp4")             # its video: its own, else another of it
        lk = saved_look(out)
        lrc = lyr.path_for(gl.ROOT, s.stem)
        stamp = lrc.stat().st_mtime_ns if lrc.is_file() else 0             # a still with lyrics follows their timing
        checks, unmarked = 0, False                                    # lines whose timing is doubted, not left out; and a
        if stamp:                                                      # timing by listening from before doubts were marked
            try:
                body = lyr.read_text_any(lrc)
                gone = lyr.outs_of(body)
                checks = sum(1 for k in lyr.checks_of(body) if k not in gone)
                unmarked = timing.is_auto(body) and (timing.rules_of(body) or 0) < 3
            except (OSError, ValueError):
                pass
        rows.append({"title": s.stem, "file": str(s), "added": s.parent != songs_dir, "done": s in done, "video": str(out) if s in done else None,
                     "look": None if lk is None else {"main": lk.main, "drop": lk.drop, "circle": lk.circle, "palette": lk.palette, "seed": lk.seed},
                     "drops": cfg.get("drops", {}).get(s.stem), "kept": _kept_list(s, cfg), "seconds": secs.get(s, 180.0),
                     "lyrics": "timed" if stamp else "written" if tagged.get(s) or timing.text_path(gl.ROOT, s.stem).is_file() else None,
                     "lyrics_stamp": stamp,
                     "lyrics_checks": checks,
                     "lyrics_unmarked": unmarked,
                     "lyrics_on": s.stem not in (cfg.get("lyrics_off") or []),
                     "lyrics_style": (cfg.get("lyrics_styles") or {}).get(s.stem),
                     "colors": (cfg.get("colors") or {}).get(s.stem)})
    estimate = {}
    gpu = cfg["video"].get("encoder") == "gpu"
    for name, q in cfg["quality"].items():                     # the same size formula as the runner's plan
        scale = (q["width"] * q["height"] * q["fps"] / (2560 * 1440 * 60)) ** 0.6 * (q.get("gpu_size", 1.0) if gpu else 1.0)
        estimate[name] = {"mb_per_s": round(MB_PER_S * scale, 3), "render_x": RENDER_X.get(name, 1.0)}
    import shutil
    drive = next((p for p in (out_dir, *out_dir.parents) if p.is_dir()), None)    # the folder may not exist yet
    try:
        free = shutil.disk_usage(drive).free if drive else 0
    except OSError:
        free = 0
    say({"api": API, "root": str(gl.ROOT), "songs_dir": str(songs_dir or ""), "output_dir": str(out_dir), "songs": rows,
         "visuals": visuals, "default": default, "quality": cfg["video"]["quality"], "qualities": cfg["quality"],
         "estimate": estimate, "settings": _settings(cfg), "problems": problems, "free_bytes": free,
         "badge_has_equalizer": _badge_has_equalizer(cfg)})
    return 0


def _badge_has_equalizer(cfg: dict) -> bool:
    """Settings' badge has an equalizer printed round its name (cover.has_equalizer): Settings then offers to play it."""
    from . import cover
    return cover.has_equalizer(str(cfg["look"].get("badge") or ""))


def render(job: dict) -> int:
    from .__main__ import Job, run, _preflight as preflight
    from . import cover, looks
    over = clean(job.get("settings") or {})
    cfg = config.load(over)
    if "rings" in over.get("look", {}):       # the job's own rings, whole: a ring chosen in user.json since is not its
        cfg["look"]["rings"] = over["look"]["rings"]
    songs_dir, out_dir, songs, done = _world(cfg)
    quality = job.get("quality") or cfg["video"]["quality"]
    with quiet():
        problems = preflight(cfg, songs_dir, quality, _has_added(songs, songs_dir))
    if problems or not songs:
        say({"event": "error", "message": "\n".join(problems) or f"No songs in {songs_dir}"})
        return 1
    want = job.get("songs", "new")
    if want == "all":
        sel = songs
    elif want == "new":
        sel = [s for s in songs if s not in done]
    elif not isinstance(want, list) or not all(isinstance(t, str) for t in want):
        raise ValueError('"songs" must be "all", "new" or a list of titles')
    else:
        by_name = {s.stem.lower(): s for s in songs}
        missing = [t for t in want if t.lower() not in by_name]
        if missing:
            raise ValueError("no song called " + ", ".join(f'"{t}"' for t in missing))
        sel = list(dict.fromkeys(by_name[t.lower()] for t in want))
    look = looks.resolve(job.get("look"), cfg)
    drop, own = looks.resolve_drop(job.get("drop_look"), look, cfg), cover.tuning(job.get("colors"))
    if not look and (drop or own):
        raise ValueError('"drop_look" and "colors" go with a "look" that is asked for')
    redo = job.get("redo") or ("new" if look else "skip")
    if redo not in ("skip", "new", "keep"):
        raise ValueError('"redo" must be skip, new or keep')
    if look and redo == "keep":
        raise ValueError('"redo": "keep" keeps each song\'s saved look; "look" asks for another. Use one of them.')
    with quiet():
        return run(Job(sel, look, redo, quality, drop, own), cfg, out_dir, done, emit=say)


def still(req: dict) -> int:
    """{"song": title, "look": visual id | "default", "at": "calm" | "groove" | "drop" | seconds, "width": 960,
    "height": 540, "ring": "auto", "out": "file.png" | "file.jpg"} -> {"path", "look", "at"}

    Several pictures of one song in one go (the app's gallery): "items": [{"look", "at", "out"}, ...] instead of
    look/at/out. The song is analysed and the GPU set up once; one {"path", "look", "at"} line per picture as it is
    written, in order. A picture that fails gives {"path": null, "look", "at", "message"} and the rest go on.
    An item's "colors" are the song's own colours for that picture (null: none), in place of the saved ones (the app's
    Colours sheet shows them before they are saved). Its "drop_look" is the look the drops switch to, and its "ring" and
    "drop_ring" are the two looks' rings, in place of the request's."""
    _still_batch(req, {})
    return 0


def stills(more) -> int:
    """The app's picture lane: `still` requests, one JSON object a line on stdin (more), each answered as `still`
    answers it, then {"event": "batch"} closes it (a request that fails says {"event": "error", "message"} first). The
    end of stdin ends the process.
    What a request sets up stays for the next one: the song's analysis and cover, the pictures made of the cover, the
    graphics and every scene compiled (a second or more to start, against tens of milliseconds a picture after that).
    Each is made again when what it came from has changed meanwhile: the song's file (another song: all that is the
    song's), its drops or a setting that changes its analysis, a shader on disk, the picture's size. Settings are read
    again for every request, as `still` reads them.
    While no request waits, the process gets ready for one (_still_warm): the graphics for the app's 640x360 pictures,
    then each scene compiled, one at a time, a request taking its turn between two. The app keeps one such process
    spare, for the moment it must end the one at work (another song asked for while it is busy).
    more: stdin's file descriptor."""
    state: dict = {}
    warm = _still_warm(state)
    lines = _Lines(more)
    try:
        while True:
            line = lines.next(wait=warm is None)
            if line == b"":                                      # nothing asked yet: a step of getting ready
                try:
                    with quiet():
                        next(warm)
                except StopIteration:
                    warm = None
                except Exception:                                # (_still_warm leaves what fails to its picture)
                    warm = None
                continue
            if line is None:
                return 0
            try:
                req = json.loads(line.decode("utf-8-sig") or "null")
                if not isinstance(req, dict):
                    raise ValueError("the request must be a JSON object")
                _still_batch(req, state)
            except (Exception, SystemExit) as e:                     # a song that cannot be read, a wrong request
                message = f"the request is not JSON: {e}" if isinstance(e, json.JSONDecodeError) else f"missing: {e}" if isinstance(e, KeyError) else str(e)
                say({"event": "error", "message": message or type(e).__name__})
            say({"event": "batch"})
    finally:
        _still_close(state)


class _Lines:
    """The lines on a pipe (stdin), read with os.read on this thread only. Whether one has come is asked of the pipe
    (PeekNamedPipe), which does not wait. A thread waiting in a read of stdin would make the process hang: Windows holds
    every DLL loaded meanwhile (numpy's, the graphics driver's) until that read returns, as each DLL's C runtime asks the
    standard handles what they are when it starts."""

    def __init__(self, fd: int):
        self.fd, self.buf, self.ended = fd, b"", False
        if sys.platform == "win32":
            import msvcrt
            msvcrt.setmode(fd, os.O_BINARY)

    def _waiting(self) -> bool:
        """Bytes, or the pipe's end, are there to read without waiting."""
        if sys.platform != "win32":
            import select
            return bool(select.select([self.fd], [], [], 0)[0])
        import ctypes
        import msvcrt
        from ctypes import wintypes
        avail = wintypes.DWORD(0)
        ok = ctypes.windll.kernel32.PeekNamedPipe(wintypes.HANDLE(msvcrt.get_osfhandle(self.fd)), None, 0, None, ctypes.byref(avail), None)
        return not ok or avail.value > 0                         # an error is the pipe's end (or not a pipe): the read says

    def next(self, wait: bool) -> bytes | None:
        """The next whole line; None at the end of the input; b"" when none has come yet and not to wait for one."""
        while b"\n" not in self.buf:
            if self.ended:
                line, self.buf = self.buf, b""
                return line or None
            if not wait and not self._waiting():
                return b""
            data = os.read(self.fd, 1 << 16)
            if data:
                self.buf += data
            else:
                self.ended = True
        line, self.buf = self.buf.split(b"\n", 1)
        return line + b"\n"


def _still_warm(state: dict):
    """Steps that get a `stills` process ready before its first request, one a call: the engine for the app's pictures
    (640x360, 2 samples, as _still_batch makes it) unless a request has made one, then every scene the app shows
    compiled on it, in the order it asks for them (the Default looks, the rings, the worlds, the new ones, the legacy
    ones; not those in testing). A scene that does not compile is left for its picture to say so."""
    from . import gl, preview
    yield
    if state.get("eng") is None:
        a = SimpleNamespace(res="640x360", samples=2)
        state["eng"], state["look"] = preview._engine(a), (a.res, a.samples, _shaders_stamp())
        yield
    eng = state["eng"]
    rank = {"optin": 0, "circle": 1, "main": 2, "pick": 3, "legacy": 4}
    order = sorted((min(rank.get(r, 9) for r in m["roles"]), sid) for sid, m in gl.manifest().items())
    for r, sid in order:
        if r == 9 or state.get("eng") is not eng:               # testing only; or a request made another engine meanwhile
            continue
        try:
            preview._load(eng, sid)
        except Exception:
            pass
        yield


def _still_batch(req: dict, state: dict) -> None:
    """One `still` request; state keeps what it sets up for the next one (stills), {} for one alone."""
    from concurrent.futures import ThreadPoolExecutor
    from . import gl, lyrics as lyr, timing
    cfg = config.load()
    items = req.get("items") or [{"look": req.get("look", "default"), "at": req.get("at", "drop"), "out": req["out"]}]
    a = SimpleNamespace(song=req["song"], fps=60, res=f'{int(req.get("width", 960))}x{int(req.get("height", 540))}',
                        samples=int(req.get("samples", 2)), palette=req.get("palette", "cover"), ring=req.get("ring", "auto"),
                        no_disc=False, seed=float(req.get("seed", 0.37)))
    with quiet():
        song, eng = _still_setup(a, state)
    # As a render would draw it: the channel look in the colours Settings chose, no ring when rings are off.
    man, colors = gl.manifest(), cfg["look"].get("emblem_colors", "cover")
    if "ring" not in req and not cfg["look"].get("circle", True):
        a.ring = "none"
    a.asked_ring = a.ring                                            # "auto": each look's own ring ([look] rings), else its first
    saved = (cfg.get("colors") or {}).get(song.name)
    lrc = lyr.path_for(gl.ROOT, song.name)
    lines = lyr.parse_lrc(lyr.read_text_any(lrc), song.f.duration) if timing.wanted(cfg, song.name) and lrc.is_file() else []
    with ThreadPoolExecutor(max_workers=1) as pool:
        try:
            with quiet():
                ahead = _make_ahead(pool, eng, song, items, req, cfg, man, colors, saved, a)
        except Exception:                                            # only a head start: each picture makes what it needs
            ahead = {}
        for it in items:
            _still_item(it, req, cfg, man, colors, saved, a, eng, song, lines, ahead)


def _still_item(it, req, cfg, man, colors, saved, a, eng, song, lines, ahead) -> None:
    """One picture of a `still` request, answered with say()."""
    from . import cover, looks, lyrics as lyr, preview, timing
    scene, at = it.get("look", "default"), str(it.get("at", "drop"))
    try:
        scene = looks.resolve(scene, cfg) or cfg["look"].get("default", "emblem")
        kind = "emblem" if man.get(scene, {}).get("disc_art") == "emblem" else "world"
        if kind in ahead:                                            # its cover's pictures were made on a thread: join them
            job, made = ahead.pop(kind)
            try:
                job.result()
            except Exception:
                pass
            memo = song.__dict__.setdefault("_dressed", {})
            for key, value in made.items():
                memo.setdefault(key, value)
        if "palette" not in req:
            a.palette = colors if kind == "emblem" else "cover"
        a.tuning = cover.tuning(it["colors"] if "colors" in it else saved)
        with quiet():
            world = preview._load(eng, scene)
            other = looks.resolve_drop(it.get("drop_look"), scene, cfg)
            drop = preview._load(eng, other) if other else None

            def ring(w, asked):                                        # the ring chosen for this look, as a render uses it
                own = (cfg["look"].get("rings") or {}).get(w.id)
                return own if asked == "auto" and own in w.rings else asked
            a.ring = ring(world, it.get("ring") or a.asked_ring)
            a.drop_ring = ring(drop, it.get("drop_ring") or ("auto" if cfg["look"].get("circle", True) else "none")) if drop else "auto"
            if eng.lyrics is not None:
                eng.lyrics.release()                                    # the engine may stay for the next request
            eng.lyrics, eng.layout = None, (0.0, 1.0)
            if lines:                                                   # the song's lyrics, as its video shows them
                eng.lyrics = lyr.Track(eng, lines, timing.style_for(cfg, song.name), preview._pal(song, world, a),
                                       cfg["title"]["font"], world=world.meta.get("disc_art") != "emblem")
                eng.layout = lyr.LAYOUT if cfg["look"].get("lyrics_room", True) else (0.0, 1.0)
            img = preview.shot(eng, song, world, preview._frame_index(song.f, at), a, drop)
            preview._save(img, Path(it["out"]))
        say({"path": str(it["out"]), "look": scene, "at": at})
    except Exception as e:                                           # a scene that does not compile, a full disk
        say({"path": None, "look": scene, "at": at, "message": str(e)})


def _make_ahead(pool, eng, song, items, req, cfg, man, colors, saved, a) -> dict:
    """The slow pictures of the song's cover (a world's enlarged cover; a Default look's backdrop and badge: a few
    tenths of a second each) that the batch needs for another kind of look than its first picture's, and that the song
    does not have yet, set going on pool while the first picture is made: {kind: (the job, the dict it fills)}.
    _still_item joins a kind's when it comes to it. The job works on a copy of the song (its own memos), so nothing is
    written from two threads at once. What fails here is left to the picture it is for, which says so as before."""
    import copy
    from . import cover, looks, preview
    memo = song.__dict__.setdefault("_dressed", {})
    first, wanted = None, {}
    for it in items:
        try:
            scene = looks.resolve(it.get("look", "default"), cfg) or cfg["look"].get("default", "emblem")
            kind = "emblem" if man.get(scene, {}).get("disc_art") == "emblem" else "world"
            first = first or kind
            if kind == first or kind in wanted or (kind == "world" and ("big",) in memo) or (kind == "emblem" and any(k[0] == "backdrop" for k in memo)):
                continue
            b = SimpleNamespace(**vars(a))
            if "palette" not in req:
                b.palette = colors if kind == "emblem" else "cover"
            b.tuning = cover.tuning(it["colors"] if "colors" in it else saved)
            wanted[kind] = (b, preview._load(eng, scene))           # compiled here: the graphics are this thread's
        except Exception:
            continue
    jobs = {}
    for kind, (b, world) in wanted.items():
        twin = copy.copy(song)
        twin.__dict__["_palettes"] = dict(song.__dict__.get("_palettes", {}))
        made = dict(memo)
        jobs[kind] = (pool.submit(preview.pictures, twin, b, eng.h, world, memo=made), made)
    return jobs


def _still_setup(a, state: dict):
    """(the song, the engine) for a `still` request: the ones state kept from the request before while they still hold,
    else made again and kept there. The song's file is another (another song, or a new master of it): the song again,
    all of it. Its analysis is another (its drops, a setting): the song again, its cover and the pictures made of it
    kept. The shaders on disk or the picture's size changed: the engine again. Another song keeps the engine: it compiles
    each scene once (a tenth of a second to more than half a second each), and every frame sets all that is the song's
    (as preview's review draws several songs with one engine)."""
    from . import preview
    path = preview._song(a.song)
    st = Path(path).stat()
    file = (str(Path(path).resolve()), st.st_size, st.st_mtime_ns)
    if state.get("file") != file:
        for key in ("analysis", "song", "art", "dressed"):
            state.pop(key, None)
        state["file"] = file
    analysis = preview.analysis_key(path, a.fps)
    if state.get("analysis") != analysis:
        if state.get("art") is None:
            state["art"] = preview.cover_art(path)
        song = preview.Song(path, preview.features(path, a.fps), state["art"])
        song.__dict__["_dressed"] = state.setdefault("dressed", {})   # the cover's pictures (preview.dress) outlive a new drop list
        state.update(analysis=analysis, song=song)
    look = (a.res, a.samples, _shaders_stamp())
    if state.get("look") != look:
        if state.get("eng") is not None:
            state.pop("eng").close()
        state["eng"] = preview._engine(a)
        state["look"] = look
    return state["song"], state["eng"]


def _still_close(state: dict) -> None:
    """Lets go of what _still_setup kept: the engine's graphics context first (its textures and programs with it)."""
    if state.get("eng") is not None:
        state["eng"].close()
    state.clear()


def _shaders_stamp() -> tuple:
    """Every shader file's path, size and modified time: one edited, added or removed changes it."""
    root, out = config.ROOT / "shaders", []
    for folder, _, files in os.walk(root):
        for name in files:
            try:
                st = os.stat(os.path.join(folder, name))
            except OSError:
                continue
            out.append((folder, name, st.st_size, st.st_mtime_ns))
    return tuple(sorted(out))


def covers(req: dict) -> int:
    """{"out_dir": folder, "size": 160} -> one {"title", "path"} per song as its cover is written (or found there
    already, made from this very file), then {"event": "end", "count": n}. A song without a cover has "path": null.

    Beside each <title>.jpg a <title>.key holds the file it was made from: its path, size and modified time. Any
    change makes a new one. "Newer than the song" was not enough: the owner's songs moved to FLACs dated before the
    pictures (made from the old MP4s), and a tagger that puts new art in keeps the file's date."""
    from concurrent.futures import ThreadPoolExecutor
    from . import cover
    cfg = config.load()
    _, _, songs, _ = _world(cfg)
    dst, size, n = Path(req["out_dir"]), int(req.get("size", 160)), 0
    dst.mkdir(parents=True, exist_ok=True)

    def make(s: Path) -> str | None:
        """The song's small cover, made when it is not there from this very file; its path, or None (no cover in the file,
        or one that cannot be read). Runs on a worker thread: ffmpeg does the reading, the threads only wait for it."""
        out, key = dst / (s.stem + ".jpg"), dst / (s.stem + ".key")
        try:
            st = s.stat()
            stamp = f"{s.resolve()}|{st.st_size}|{st.st_mtime_ns}|{size}"
            if not (out.exists() and key.exists() and key.read_text(encoding="utf-8") == stamp):
                img = cover.square(cover.load(str(s))).convert("RGB").resize((size, size))
                buf = io.BytesIO()                                   # whole or not at all: a killed run leaves no half cover
                img.save(buf, "JPEG", quality=88)
                config.write_atomic(out, buf.getvalue())
                config.write_atomic(key, stamp)
            return str(out)
        except Exception:
            return None

    # Several at once (a first start reads 40 songs' covers: 9 s one by one), answered in the list's order as they come;
    # only this thread writes the answers (say() writes to the app, whatever quiet() has done with print).
    with quiet(), ThreadPoolExecutor(max_workers=max(1, min(6, os.cpu_count() or 1))) as pool:
        for s, path in zip(songs, pool.map(make, songs)):
            say({"title": s.stem, "path": path})
            n += path is not None
    say({"event": "end", "count": n})
    return 0


def settings(given: dict) -> int:
    """Save the app's settings: user.json in the project folder holds exactly what was given (checked).
    An empty object puts everything back to config.toml."""
    from . import gl, looks
    path = gl.ROOT / "user.json"
    base = config.load(user=False)
    old = _user()
    # Only what differs from config.toml, so a later default still reaches you; but a value you chose stays
    # chosen even when it equals today's default.
    new = _changed(clean(given), _settings(base), old)
    # A quality or default look an update renamed or retired is let go, so config.toml's applies. Refusing it would
    # refuse every save: the app sends back what it was told was in force. (config.toml's own are checked before a
    # release: checks().)
    for section, key, known in (("video", "quality", base["quality"]), ("look", "default", looks.visuals())):
        if new.get(section, {}).get(key, None) not in (None, *known):
            del new[section][key]
            if not new[section]:
                del new[section]
    merged = config.load(new, user=False)
    if merged["songs_dir"] and config.inside(gl.ROOT / merged["output_dir"], Path(merged["songs_dir"])):
        raise ValueError("The videos folder cannot be the songs folder or inside it: the songs folder is only read.")
    for kept in ("drops", "found_drops", "lyrics_off", "lyrics_styles", "lyrics_no_parens", "colors"):   # what the app keeps per
        if old.get(kept):                                         # song (drops and the finder's they keep as found, lyrics off,
                                                                  # their styles, ( ) left out, colours): it stays
            new[kept] = old[kept]
    _write_user(new)
    say({"saved": str(path), "settings": _settings(config.load())})
    return 0


def _changed(new: dict, base: dict, kept: dict | None = None) -> dict:
    """new without the values config.toml already gives them. A value user.json (kept) holds stays chosen, even when
    it equals today's default, until it is changed: changed back to config.toml's value, it is let go."""
    kept = kept if isinstance(kept, dict) else {}
    out = {}
    for k, v in new.items():
        b = base.get(k)
        if isinstance(v, dict):
            if sub := _changed(v, b if isinstance(b, dict) else {}, kept.get(k)):
                out[k] = sub
        elif not _same(k, v, b) or (k in kept and v == kept[k]):
            out[k] = v
    return out


def _same(k: str, v, b) -> bool:
    """v is config.toml's b (folders compared as Windows does)."""
    if k in ("songs_dir", "output_dir") and isinstance(v, str) and isinstance(b, str):
        return os.path.normcase(os.path.normpath(os.path.expanduser(v))) == os.path.normcase(b)
    return v == b


def _user() -> dict:
    """user.json as a table; {} when there is none. A damaged one is kept beside it as user.damaged-<time>.json,
    not lost. One that cannot be read just now (held by another program) raises OSError: it is not damaged."""
    import time
    path = config.ROOT / "user.json"
    try:
        data = json.loads(path.read_text(encoding="utf-8"))
        config.merge(config.load(user=False), data)                  # raises when config.load could not use it
        return data
    except FileNotFoundError:
        return {}
    except ValueError:
        pass
    try:
        os.replace(path, path.with_name(time.strftime("user.damaged-%Y%m%d-%H%M%S.json")))
    except OSError:
        pass
    return {}


def _write_user(data: dict) -> None:
    """user.json written whole or not at all: a crash or two saves at once never leave half a file."""
    config.write_atomic(config.ROOT / "user.json", json.dumps(data, indent=1, ensure_ascii=False))


def _drop_entry(x, seconds: float, last: float | None = None):
    """One drop as the settings write it: 73.4 (main) or "113.00 soft", to the millisecond when it was given so (64.05,
    "61.735 soft"). ValueError says what is wrong: a time outside the song, or after `last`, the latest moment a drop
    can start (analyze.last_start: none is drawn in the 2 s after the music ends, so none is taken there either)."""
    if isinstance(x, bool) or not isinstance(x, (int, float, str)):
        raise ValueError("a drop is a time in seconds, or \"<seconds> soft\"")
    soft = isinstance(x, str) and x.strip().lower().endswith("soft")
    try:
        t = float(str(x).lower().replace("soft", "").strip())
    except ValueError:
        raise ValueError(f'"{x}" is not a drop: a time in seconds, or "<seconds> soft"') from None
    ms = round(t * 1000) if math.isfinite(t) else 0               # kept to the millisecond, and judged so
    if not 0 < ms or t >= seconds:
        raise ValueError(f"a drop at {t:.3f} s is outside the song (0 to {seconds:.1f} s)")
    if last is not None and ms > round(last * 1000):
        raise ValueError(f"a drop at {t:.3f} s is after the music ends: the last place a drop can start is {last:.3f} s")
    t = ms / 1000
    return f"{_ms(t)} soft" if soft else t


def _ms(t: float) -> str:
    """Seconds as the settings write a soft drop's: two decimals (113.00), three when the millisecond is not 0."""
    s = f"{t:.3f}"
    return s[:-1] if s.endswith("0") else s


def _song_path(title: str) -> Path:
    cfg = config.load()
    _, _, songs, _ = _world(cfg)
    hit = next((s for s in songs if s.stem.lower() == str(title).lower()), None)
    if hit is None:
        raise ValueError(f'no song called "{title}"')
    return hit


def timeline(req: dict) -> int:
    """{"song": title, "points": 1200} -> {"title", "seconds", "last": the latest moment a drop can start (none is drawn
    in the 2 s after the music), "level": [points x 0..1, the loudness, peak per slot], "hits": [[seconds, strength],
    ...] the hard hits (the editor snaps a drop to one within 0.12 s; a saved time is used as it is), "found": [{"t",
    "main", "confidence": "strong" | "check", "reason": why it deserves a listen (only with "check": "Two possible
    starts", "Main and soft are close", ...), "tick", "end": where it starts and ends and "next": where the next one
    starts, in ticks of analyze.RATE}] what the drop finder finds on its own (a list by ear has no confidence: it is the
    truth), "pinned": the song's list by ear or null, "kept": the drops of that list that are still the finder's as it
    found them ([{"t", "tick", "end", "next"}], saved with it: drops) or null, "file": the song file as read (its size
    and age: a list saved with "kept" names it), "source": "app" (user.json), "config" (config.toml) or null}. The
    analysis is the one renders and stills read (cached in .cache, one a song for every quality), so a second call is
    quick."""
    from . import analyze, preview
    song = _song_path(req["song"])
    cfg = config.load()
    with quiet():
        f = preview.features(str(song), 60, pins=None, find=True)
    points = max(100, min(4000, int(req.get("points", 1200))))
    import numpy as np
    level = f.s["level"]
    edges = np.linspace(0, len(level), points + 1).astype(int)
    peaks = [float(level[a:max(b, a + 1)].max()) for a, b in zip(edges[:-1], edges[1:])]
    top = max(max(peaks), 1e-6)
    hits = [[round(float(j) / f.fps, 3), round(float(s), 2)] for j, s, *_ in f.hits if s >= 0.6]
    found = [{"t": round(x["t"], 3), "main": x["main"], "confidence": x["confidence"], **({"reason": x["reason"]} if x["reason"] else {}),
              "tick": x["tick"], "end": x["end"], "next": x["next"]} for x in f._part.get("found", [])]
    user = (_user().get("drops") or {}).get(song.stem)
    pinned = cfg.get("drops", {}).get(song.stem)
    say({"title": song.stem, "seconds": round(f.duration, 3), "last": analyze.last_start(f._heard),
         "level": [round(p / top, 3) for p in peaks], "hits": hits, "found": found, "pinned": pinned,
         "kept": _kept_list(song, cfg), "file": preview.file_id(str(song)),
         "source": "app" if user is not None else "config" if pinned is not None else None})
    return 0


def _kept_list(song: Path, cfg: dict) -> list | None:
    """The drops of the song's list that are still the finder's as it found them, as the engine uses them now
    (preview.kept_drops): [{"t", "tick", "end", "next"}], or None."""
    from . import preview
    try:
        kept = preview.kept_drops(str(song), cfg, cfg.get("drops", {}).get(song.stem))
    except (OSError, ValueError):
        return None
    return [{"t": q / 1000, "tick": t, "end": e, "next": n} for q, (t, e, n) in sorted(kept.items())] if kept else None


def _found_snapshot(song: Path, saved: list, kept, file) -> dict | None:
    """What user.json [found_drops] keeps for a list saved with "kept" (the drops in it that are still the finder's, as
    the editor sends them): {"file", "rate", "drops": [{"t", "tick", "end", "next"}]}, each drop at a millisecond of the
    saved list whose tick shows as it; None when none is, or the timeline was read from another file (the song was
    replaced since: its ticks are another song's)."""
    from . import analyze, preview
    now = preview.file_id(str(song))
    if not isinstance(kept, list) or not kept or (file is not None and file != now):
        return None
    snap = {"file": now, "rate": analyze.RATE, "drops": [e for e in kept if isinstance(e, dict)]}
    good = preview.kept_drops(str(song), {"found_drops": {song.stem: snap}}, saved) or {}
    snap["drops"] = [{"t": q / 1000, "tick": t, "end": e, "next": n} for q, (t, e, n) in sorted(good.items())]
    return snap if snap["drops"] else None


def drops(req: dict) -> int:
    """{"song": title, "drops": [73.4, "113.0 soft", ...] | null, "kept": [{"t", "tick", "end", "next"}, ...], "file"}
    -> {"saved", "pinned", "kept", "source"}. The list goes to user.json [drops] (config.toml keeps its own list; this
    one wins for the song), each time as given, to the millisecond. null removes it: the song goes back to its
    config.toml list, or to the drop finder. A drop after the music has ended (analyze.last_start, on the song's
    analysis: the timeline made it) is refused, not saved and left out of the video.
    "kept": the drops of the list that are still the finder's own as it found them (the timeline's "found" ticks),
    saved with it in the same write (user.json [found_drops], _found_snapshot), for "file" (the timeline's: none given,
    the song file now): the engine then draws them exactly as found (docs/AUDIO_TIMING_REVIEW.md 3). A save without it
    keeps none: every drop of the list is then a time placed by ear."""
    song = _song_path(req["song"])
    want = req.get("drops")
    user = _user()
    table = user.setdefault("drops", {})
    found = user.setdefault("found_drops", {})                   # the finder's drops a list keeps as found: saved with it
    found.pop(song.stem, None)
    if want is None:
        table.pop(song.stem, None)
    else:
        if not isinstance(want, list):
            raise ValueError('"drops" must be a list of drops ([] for none), or null')
        from . import analyze, preview
        from .encode import duration
        seconds = duration(song)
        last = None
        if want:
            with quiet():
                last = analyze.last_start(preview.heard(str(song), bool(config.load()["timing"]["trim_silence"])))
        table[song.stem] = sorted((_drop_entry(x, seconds, last) for x in want), key=lambda x: float(str(x).split()[0]))
        snap = _found_snapshot(song, table[song.stem], req.get("kept"), req.get("file"))
        if snap is not None:
            found[song.stem] = snap
    if not found:
        user.pop("found_drops", None)
    if not table:
        user.pop("drops", None)
    _write_user(user)
    cfg = config.load()
    say({"saved": str(config.ROOT / "user.json"), "pinned": cfg.get("drops", {}).get(song.stem), "kept": _kept_list(song, cfg),
         "source": "app" if song.stem in table else "config" if song.stem in cfg.get("drops", {}) else None})
    return 0


def colors(req: dict) -> int:
    """{"song": title} -> {"title", "cover": five colours from its cover, "emblem": the channel's own, "palettes": {name:
    five}, "colors": the song's own (user.json [colors]) or null, "lightness": the Oklab lightness the looks were tested
    with, per stop}: what the app's Colors sheet starts from. Colours are "#rrggbb", background to hot accent.
    {"song", "set": {...} | null} saves the song's own colours instead, and how its picture reacts (cover.tuning says
    what they may hold; null or {}: none, the look's own colours and Settings' reactions again) -> {"saved", "colors"}."""
    from . import cover, gl
    song = _song_path(req["song"])
    if "set" in req:
        own = cover.tuning(req["set"])
        user = _user()
        table = user.setdefault("colors", {})
        if own:
            table[song.stem] = own
        else:
            table.pop(song.stem, None)
        if not table:
            user.pop("colors", None)
        _write_user(user)
        say({"saved": str(gl.ROOT / "user.json"), "colors": own})
        return 0
    cfg = config.load()
    from . import preview
    with quiet():
        art = preview.cover_art(str(song))                      # cover.load, kept on disk like the pictures' (ffmpeg: 0.3 s)
    say({"title": song.stem, "cover": cover.palette(art), "emblem": cover.emblem_palette(), "palettes": gl.palette_hex(),
         "colors": (cfg.get("colors") or {}).get(song.stem), "lightness": [light for light, _ in cover._LC]})
    return 0


def encoders(req: dict) -> int:
    """{} -> {"gpu": {"maker": "AMD", "codec": "h264_amf"} | null}: the graphics card encoder a render here would use with
    [video] encoder = "gpu" (stviz/encode.py: the first of NVIDIA, AMD, Intel whose test encode decodes right). A second
    or two: a test encode per mode tried."""
    from . import encode
    found = encode.gpu_encoder()
    say({"gpu": {"maker": found[0], "codec": found[1]} if found else None})
    return 0


def audio(req: dict) -> int:
    """{"song": title, "start": seconds, "seconds": 10, "out": "clip.wav"} -> {"path"}: that stretch of the song as
    16-bit WAV, decoded by ffmpeg exactly as the analysis hears it (the edit list honoured)."""
    import subprocess
    song = _song_path(req["song"])
    out = Path(req["out"])
    out.parent.mkdir(parents=True, exist_ok=True)
    start, dur = max(0.0, float(req.get("start", 0.0))), max(0.5, min(1800.0, float(req.get("seconds", 10.0))))  # a whole song: timing lyrics
    rate = 48000
    if dur > 900.0:
        try:                                                         # past 15 minutes: no more memory in the app than 15
            r = subprocess.run(["ffprobe", "-v", "error", "-show_entries", "format=duration", "-of", "csv=p=0", str(song)],
                               capture_output=True, text=True, timeout=30)
            long_ = float(r.stdout.strip()) - start > 900.0
        except (subprocess.TimeoutExpired, ValueError, OSError):
            long_ = True                                             # it cannot say: the long side, so that it fits
        rate = 24000 if long_ else 48000
    part = out.with_name(f"{out.stem}.{os.getpid()}.part.wav")          # a killed cut leaves no half clip under the name
    try:
        try:
            r = subprocess.run(["ffmpeg", "-y", "-v", "error", "-ss", f"{start:.3f}", "-t", f"{dur:.3f}", "-i", str(song), "-vn",
                                "-ac", "2", "-ar", str(rate), "-c:a", "pcm_s16le", str(part)], capture_output=True, text=True,
                               timeout=120)
        except subprocess.TimeoutExpired:
            raise OSError("cutting the song took too long: is the drive it is on still there?") from None
        if r.returncode != 0:
            raise OSError(f"ffmpeg could not cut the song: {r.stderr.strip()[-300:]}")
        config.replace(part, out)
    finally:
        part.unlink(missing_ok=True)                                     # whatever happened, no half clip stays
    say({"path": str(out), "start": start, "seconds": dur})
    return 0


def lyrics(req: dict) -> int:
    """{"song": title} -> the song's lyrics as they stand: {"lines": [[start, text], ...] (timed; else []),
    "timed": "auto" (by listening) | "hand" (set in the app's timing editor) | "own" (an LRC given) | null,
    "written": text | null, "from": "app" | "song" | null, "on": bool, "model": bool (the speech model is here),
    "to_fetch": bytes, "timed_lines": [{"t0": seconds | null, "text", "words": [word starts], "end": seconds | null,
    "check": "unheard" | "odd" | "moved" | null}, ...] (every line in song order, for the timing editor; from the
    song's own LRC tag when nothing is timed yet; written lines a timing lacks are in it, untimed), "written_lines":
    [the lines to time, when not timed], "marked": bool (the timing carries its doubts: false for an automatic one
    made before they were marked), "before": bool (a timing by hand keeps the one it replaced, which
    "forget_timing" brings back)}.

    What changes them, in the same request, before the answer:
      "text": "..."  lyrics given in the app. Plain text is kept to be timed (lyrics/<title>.txt) and wins over the
                     song's tags; LRC text (with times) is used as it is; "" forgets what the app was given. The old
                     timing goes either way (the owner's own LRC is kept beside it as <title>.lrc.old).
      "timing": {"lines": [...]}  a timing set by hand (the shape of "timed_lines"), saved as lyrics/<title>.lrc: never
                     timed again. The timing it replaces (by listening, or an LRC given) is kept as <title>.before.lrc;
                     the written lyrics (<title>.txt, the song's tags) are not touched. Times never go back.
      "forget_timing": true  the timing by hand goes (kept as <title>.lrc.old) and the one before it comes back.
      "on": bool     the song's lyrics in its video, or not (user.json "lyrics_off").
      "skip_parens": bool  leave the song's words in ( ) out (user.json "lyrics_no_parens"); the timing made with the
                     other choice goes, so they are timed again.
      "style": name  the song's own lyrics style (karaoke, highlight, rise, cinema), or null for Settings' (user.json
                     "lyrics_styles"). The answer has "style" (its own or null) and "default_style" (Settings').
      "time": true   time the written lyrics now, by listening ({"event": "progress", "frac"} lines first; the
                     answer then has "heard": the share of the words the model heard). Needs the speech model."""
    from . import gl, lyrics as lyr, timing
    song = _song_path(req["song"])
    title, root = song.stem, gl.ROOT
    lrc, txt = lyr.path_for(root, title), timing.text_path(root, title)
    before = lrc.with_name(f"{title}.before.lrc")

    def own() -> bool:
        try:
            return lrc.is_file() and not timing.is_auto(lyr.read_text_any(lrc))
        except OSError:
            return False

    if "text" in req:
        text = str(req["text"] or "").replace("\r\n", "\n").strip()
        # Words that are the lines the LRC already times (Save pressed on the way out, a blank line added) leave the
        # timing and its way back as they are. New words take a timing by hand with them only where they changed: a
        # line that is the same keeps its times, one corrected a little keeps its start, a new one waits to be set.
        same, carried = False, None
        if lrc.is_file() and text and not timing.is_lrc(text):
            try:
                body = lyr.read_text_any(lrc)
            except OSError:
                body = ""
            old_lines = lyr.editor_lines(body)
            new_lines = timing.written_lines(text, timing.skip_parens(config.load(), title))
            same = bool(old_lines) and [" ".join(str(l["text"]).split()) for l in old_lines] == [" ".join(t.split()) for t in new_lines]
            if not same and timing.is_hand(body):
                carried = timing.carry_times(old_lines, new_lines)
        if same:
            config.write_atomic(txt, text + "\n")
        else:
            if lrc.is_file():
                if own():
                    config.replace(lrc, lrc.with_name(lrc.name + ".old"))   # the whole of the old one, kept beside
                else:
                    lrc.unlink()
            before.unlink(missing_ok=True)                      # new words: a timing of the old ones is no way back
            if text and timing.is_lrc(text):
                config.write_atomic(lrc, text + "\n")
                txt.unlink(missing_ok=True)
            elif text:
                config.write_atomic(txt, text + "\n")
                if carried and any(l["t0"] is not None for l in carried):
                    config.write_atomic(lrc, timing.hand_lrc(title, carried))
            else:
                txt.unlink(missing_ok=True)
    if "timing" in req:
        body = timing.hand_lrc(title, (req["timing"] or {}).get("lines") if isinstance(req["timing"], dict) else None)
        if lrc.is_file() and not timing.is_hand(lyr.read_text_any(lrc)):
            import shutil                                       # the first save by hand keeps what it replaces: a copy
            part = before.with_name(before.name + f".{os.getpid()}.part")   # (the song has an LRC at every moment) of its
            shutil.copyfile(lrc, part)                          # own bytes (a file in another code page stays whole)
            config.replace(part, before)
        config.write_atomic(lrc, body)
    if req.get("forget_timing"):
        if lrc.is_file() and timing.is_hand(lyr.read_text_any(lrc)):
            config.replace(lrc, lrc.with_name(lrc.name + ".old"))
        if before.is_file():
            config.replace(before, lrc)
    if "style" in req:
        style = req["style"]
        if style is not None and style not in lyr.STYLES:
            raise ValueError(f'"style" must be one of: {", ".join(lyr.STYLES)}, or null')
        user = _user()
        styles = {t: s for t, s in (user.get("lyrics_styles") or {}).items() if t != title}
        if style:
            styles[title] = style
        if styles:
            user["lyrics_styles"] = styles
        else:
            user.pop("lyrics_styles", None)
        _write_user(user)
    if "skip_parens" in req:
        if not isinstance(req["skip_parens"], bool):
            raise ValueError('"skip_parens" must be true or false')
        user = _user()
        skip = [t for t in user.get("lyrics_no_parens", []) if t != title] + ([title] if req["skip_parens"] else [])
        if skip:
            user["lyrics_no_parens"] = skip
        else:
            user.pop("lyrics_no_parens", None)
        _write_user(user)
        if lrc.is_file() and not own():                           # the timing it had was made with the other choice
            lrc.unlink()
        before.unlink(missing_ok=True)
    if "on" in req:
        if not isinstance(req["on"], bool):
            raise ValueError('"on" must be true or false')
        user = _user()
        off = [t for t in user.get("lyrics_off", []) if t != title] + ([] if req["on"] else [title])
        if off:
            user["lyrics_off"] = off
        else:
            user.pop("lyrics_off", None)
        _write_user(user)
    heard = None
    if req.get("time"):
        text, _ = timing.written(root, song)
        if not text:
            raise ValueError(f"{title} has no lyrics to time: give them in the app, or in the song file's tags")
        if timing.is_lrc(text):
            config.write_atomic(lrc, text)
        else:
            if not timing.ready():
                raise ValueError("The speech model is not downloaded yet (Settings, Lyrics).")
            seen = lyr.read_text_any(lrc) if lrc.is_file() else None
            with quiet():
                body, heard = timing.time_lyrics(song, text, 0.0, title, lambda x: say({"event": "progress", "frac": round(x, 3)}),
                                                 timing.skip_parens(config.load(), title))
            if not timing.write_if_unchanged(lrc, body, seen):
                heard = None                                    # a timing by hand saved meanwhile is kept, not written over
    cfg = config.load()
    text, src = timing.written(root, song)
    lines, timed, kind, marked = [], [], None, True
    if lrc.is_file():
        body = lyr.read_text_any(lrc)
        lines = [[round(l.t0, 2), l.text] for l in lyr.parse_lrc(body)]
        timed = lyr.editor_lines(body)                            # for the app's timing editor: every line, in order
        kind = "hand" if timing.is_hand(body) else "auto" if timing.is_auto(body) else "own"
        marked = kind != "auto" or (timing.rules_of(body) or 0) >= 3
    elif text and timing.is_lrc(text):
        timed = lyr.editor_lines(text)                            # the song's own timed lyrics, not copied yet
    written_lines = timing.written_lines(text, timing.skip_parens(cfg, title)) if text and not timing.is_lrc(text) else []
    if kind in ("hand", "auto") and written_lines and not timing.times_lines(timed, written_lines):
        # A timing that lacks lines of the words (made when "Break the silence" was taken for a section label,
        # before 0.1.0.67): the editor shows them, untimed, to be set; its save writes them. A render times an
        # automatic one again (timing.prepare).
        timed = timing.carry_times(timed, written_lines)
    say({"song": title, "lines": lines, "timed": kind, "marked": marked, "before": before.is_file(),
         "written": text, "from": src, "on": title not in (cfg.get("lyrics_off") or []), "model": timing.ready(),
         "style": (cfg.get("lyrics_styles") or {}).get(title), "default_style": cfg["look"].get("lyrics_style", "highlight"),
         "skip_parens": timing.skip_parens(cfg, title),
         "timed_lines": timed,
         "written_lines": written_lines,
         "to_fetch": timing.to_fetch(), **({"heard": round(heard, 3)} if heard is not None else {})})
    return 0


def speech(req: dict) -> int:
    """{} -> {"ready": bool, "to_fetch": bytes}: is the speech model (that times lyrics) here. {"fetch": true}
    downloads what is missing first, with {"event": "progress", "done": bytes, "total": bytes} lines."""
    import time
    from . import timing
    if req.get("fetch"):
        last = [0.0]

        def show(done, total):
            if time.time() - last[0] >= 0.25 or done >= total:
                last[0] = time.time()
                say({"event": "progress", "done": done, "total": total})
        timing.fetch(show)
    say({"ready": timing.ready(), "to_fetch": timing.to_fetch()})
    return 0


def main(argv=None) -> int:
    global _out
    # A crash inside a native library (the graphics driver, ffmpeg's pipe) leaves no Python traceback: this writes where
    # it was to stderr, which the app keeps in engine.log, so a crash on someone else's machine can be read afterwards.
    import faulthandler
    faulthandler.enable()
    argv = sys.argv[1:] if argv is None else argv
    _out = io.TextIOWrapper(sys.stdout.buffer, encoding="utf-8", newline="\n") if hasattr(sys.stdout, "buffer") else sys.stdout
    cmd = argv[0] if argv else ""
    try:
        if cmd == "info":
            return info()
        if cmd == "stills":                                          # requests one a line, as they come
            return stills(sys.stdin.fileno())
        if cmd not in ("render", "still", "covers", "settings", "timeline", "drops", "audio", "lyrics", "speech", "colors", "encoders"):
            raise ValueError("say what to do: info, render, still, stills, covers, settings, timeline, drops, audio, lyrics, "
                             "speech, colors or encoders (python -m stviz.api)")
        src = Path(argv[1]).read_text(encoding="utf-8") if len(argv) > 1 else sys.stdin.buffer.read().decode("utf-8-sig")
        req = json.loads(src or "{}")
        if not isinstance(req, dict):
            raise ValueError("the request must be a JSON object")
        return {"render": render, "still": still, "covers": covers, "settings": settings, "timeline": timeline, "drops": drops,
                "audio": audio, "lyrics": lyrics, "speech": speech, "colors": colors, "encoders": encoders}[cmd](req)
    except (ValueError, KeyError, OSError) as e:                     # a wrong request, a broken settings file
        say({"event": "error", "message": str(e) if not isinstance(e, KeyError) else f"missing: {e}"})
        return 2
    except (Exception, SystemExit) as e:                             # anything else still reaches the app as words
        say({"event": "error", "message": str(e) or type(e).__name__})
        return 2


if __name__ == "__main__":
    sys.exit(main())
