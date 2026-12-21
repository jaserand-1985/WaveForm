"""The settings every entry point runs with: config.toml, then user.json, then what the caller overrides.

config.toml is written by hand and keeps its comments. user.json (project folder, optional) is written by
programs: the desktop app saves the owner's choices there, in the same shape as config.toml (only the keys it
changes). overrides is one run's own choices (a job from the app). Later sources win; tables merge key by key,
lists and plain values are replaced whole.
"""
from __future__ import annotations

import json
import os
import time
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
EXTS = (".flac", ".m4a", ".mp3", ".mp4", ".wav")                 # the song files read (a songs folder, songs added)


def _look_names() -> set[str]:
    """Every look's name as a video of it is named ("Song (Opal).mp4": __main__._video_name), lower case: each scene's
    title, its id when it has none. Read from the scenes' meta without the renderer: the quick commands list songs too."""
    import re
    names = set()
    for p in (ROOT / "shaders" / "scenes").glob("*.glsl"):
        try:
            m = re.search(r'"title"\s*:\s*"([^"]*)"', p.read_text(encoding="utf-8")[:800])
        except OSError:
            continue
        title = m.group(1) if m and m.group(1) else p.stem
        names.update({("".join(c for c in title if c not in '<>:"/\\|?*').strip() or "again").lower(), p.stem.lower()})
    return names


def made(out_dir: Path, songs: list) -> dict:
    """{song: its video} for the songs that have one in out_dir: under the song's own name, else another video of it
    ("Song (Opal).mp4", "Song (Opal 2).mp4"), the newest, as when the first was moved or deleted (the owner: "Not made"
    wanted to make again a song that had only "Unseen (Halloween Edition) (Nebula).mp4"). Only a look's name counts in
    the brackets: "Unseen (Halloween Edition)" is a song of its own, not Unseen made again."""
    import re
    try:
        files = {p.name.lower(): p for p in Path(out_dir).iterdir() if p.suffix.lower() == ".mp4"}
    except OSError:
        return {}
    names, out = None, {}
    for s in songs:
        own = files.get(f"{s.stem}.mp4".lower())
        if own is not None:
            out[s] = own
            continue
        pre, others = f"{s.stem} (".lower(), []
        for low, p in files.items():
            if low.startswith(pre) and low.endswith(").mp4") and not low.endswith(".part.mp4"):
                names = _look_names() if names is None else names
                inner = low[len(pre):-len(").mp4")]
                if inner in names or re.sub(r" \d+$", "", inner) in names:
                    others.append(p)
        if others:
            out[s] = max(others, key=lambda p: p.stat().st_mtime)
    return out

# Keys added after config.toml was first written, with the value that changes nothing.
DEFAULTS = {
    "timing": {"drops": True},                                   # false: no drop finding at all (no rings, flashes, builds)
    "video": {"encoder": "cpu"},                                 # "gpu": the graphics card encodes (stviz/encode.py), when one can
    "react": {"camera": 1.0, "kick_light": 1.0, "flash": 1.0},   # multipliers on the house reactions (gl.HOUSE)
    "look": {"default": "emblem", "emblem_colors": "cover", "badge": "",      # badge: a picture for the Default looks' disc; empty: WaveForm's
             "badge_recolor": True, "cover_recolor": False,      # the badge, the cover in the middle, in each look's colours (cover.dress)
             "lyrics": True, "lyrics_style": "highlight",        # lyrics in the video, when a song has them (stviz/lyrics.py)
             "lyrics_room": True},                                # and the figure moves up a little to make room for them
    "added_songs": [],                                           # songs from anywhere, beside the songs folder's (the app's drag and drop)
    "lyrics_off": [],                                            # songs whose lyrics stay out of their video (the app's Lyrics sheet)
    "lyrics_styles": {},                                         # song title = its own lyrics style, over [look] lyrics_style
    "lyrics_no_parens": [],                                      # songs whose words in ( ) are left out (their Lyrics editor)
    "colors": {},                                                # song title = its own colours (the app's Colours sheet; cover.tuning)
    "found_drops": {},                                           # song title = the finder's drops its list keeps as found (api.drops)
}


def merge(base: dict, over: dict) -> dict:
    """over laid on base, in place: tables key by key, everything else replaced. ValueError when over puts a plain
    value where base has a table (a hand-edited "video": "high" would break every later cfg["video"][...])."""
    if not isinstance(over, dict):
        raise ValueError("settings must be a table")
    for k, v in over.items():
        if isinstance(base.get(k), dict):
            if not isinstance(v, dict):
                raise ValueError(f'"{k}" must be a table')
            merge(base[k], v)
        elif k in base and isinstance(v, dict):                  # "songs_dir": {} is as wrong the other way round
            raise ValueError(f'"{k}" must not be a table')
        else:
            base[k] = v
    return base


def replace(src, dst, tries: int = 20) -> None:
    """os.replace, tried again for a moment while Windows refuses it because another process has dst open
    (every engine command reads user.json; info reads looks.json)."""
    for k in range(tries):
        try:
            os.replace(src, dst)
            return
        except PermissionError:
            if k == tries - 1:
                raise
            time.sleep(0.05)


def write_atomic(path, data) -> None:
    """path written whole or not at all: a temp file beside it, on disk, then renamed over it. A crash, a killed
    process or two writers at once never leave half a file (user.json, looks.json, a sidecar, a picture)."""
    path = Path(path)
    path.parent.mkdir(parents=True, exist_ok=True)
    tmp = path.with_name(f"{path.name}.{os.getpid()}.tmp")
    try:
        with open(tmp, "wb") as f:
            f.write(data.encode("utf-8") if isinstance(data, str) else data)
            f.flush()
            os.fsync(f.fileno())
        replace(tmp, path)
    finally:
        if tmp.exists():
            tmp.unlink()


def inside(path: Path, folder: Path) -> bool:
    """path is folder or somewhere inside it (case and .. ignored, as Windows does)."""
    p, f = (os.path.normcase(os.path.realpath(x)) for x in (path, folder))
    return p == f or p.startswith(f.rstrip("\\/") + os.sep)


def load(overrides: dict | None = None, root: Path | None = None, user: bool = True) -> dict:
    """The settings as a dict (user=False: config.toml alone). Raises OSError / tomllib.TOMLDecodeError /
    ValueError (a broken user.json, named)."""
    root = Path(root or ROOT)
    cfg = merge(json.loads(json.dumps(DEFAULTS)), tomllib.loads((root / "config.toml").read_text(encoding="utf-8")))   # a deep copy
    path = root / "user.json"
    if user and path.is_file():
        try:
            merge(cfg, json.loads(path.read_text(encoding="utf-8")))
        except ValueError as e:
            raise ValueError(f"{path} is damaged ({e}). Reset the settings, or fix or delete that file.") from None
    if overrides:
        merge(cfg, overrides)
    for k in ("songs_dir", "output_dir"):                       # "~/Videos/..." works on any machine
        if isinstance(cfg.get(k), str) and cfg[k]:              # songs_dir "": no folder (the app's Clear), not "."
            cfg[k] = os.path.normpath(os.path.expanduser(cfg[k]))
    return cfg
