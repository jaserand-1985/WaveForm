"""Look-dev tool: what a video will show (world + ring + cover, colours from the song's cover),
as stills, review sheets, strips, clips, timings and whole-song QA numbers.

    python -m stviz.preview still  <scene> [--at calm|groove|drop|<seconds>]      # previews/<scene>_<at>.png
    python -m stviz.preview strip  <scene> [--at <t>] [--step <s>] [--n <N>]       # previews/strip_<scene>.png
    python -m stviz.preview review <scene> [--song S] [--others "A,B,C"]           # previews/review/<scene>.jpg
    python -m stviz.preview covers <scene>                                         # previews/review/<scene>_covers.jpg
    python -m stviz.preview qa     [--scenes a,b] [--song S] [--where 3]           # whole-song numbers
    python -m stviz.preview sheet  [--scenes a,b]                                  # calm / groove / drop per scene
    python -m stviz.preview catalog [--at drop]                                    # every scene, one moment
    python -m stviz.preview matrix <scene> [--at drop]                             # all 16 named palettes
    python -m stviz.preview clip   <scene> [--start 40] [--dur 20]                 # previews/<scene>.mp4, with audio
    python -m stviz.preview reel   [--scenes a,b]                                  # previews/showreel.mp4
    python -m stviz.preview bench  [--scenes a,b]                                  # ms per frame at 2560x1440

Options every command takes:
    --song <title or path>     the song (default: preview_song in config.toml; review: review_song)
    --ring <style|none|auto>   ring style around the disc; auto = the world's first "rings" entry
    --palette cover|demo|<name>  colours: from the song's cover (default), the scene's demo_palette, or palettes.json
    --no-disc                  the world alone: no ring, no cover
    --res WxH  --samples N  --seed S  --fps N
    --out <path>               .jpg writes JPEG (quality 90), anything else PNG

Song analysis is cached in .cache/ (keyed by file, size, mtime and trim; one for every frame rate), so a second
still of the same song starts at once, and a render, a still and the Drops timeline read the same one. It is also
the reference render loop: clip() is the pipeline in 30 lines; the pipeline borrows thumb(), luminance_cells() and
flash_rate() to check every video, and analysis() to analyse its song.
"""
from __future__ import annotations

import argparse
import dataclasses
import difflib
import hashlib
import io
import json
import os
import pickle
import tempfile
import time
import tomllib
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFont

from . import config, cover
from .analyze import RATE, Features, Heard, decode, drop_mix, drop_part, frame_at, listen, ms_of, whole_drops, with_drops
from .cover import _art  # noqa: F401  (kept importable from here)
from .encode import open_encoder
from .gl import ROOT, Engine, cover_px, hex_to_linear, manifest, palettes, song_gain, song_soft

OUT = ROOT / "previews"
CACHE = ROOT / ".cache"
PREROLL = 150          # frames simulated before a still of a feedback scene
REVIEW_OTHERS = "Before We Fall,Fragments of Forever,Unstoppable"
COVER_SONGS = ("Aurora Pulse", "Aetheric Horizon", "Before We Fall", "Feather Light", "Fragments of Forever",
               "Gold to Silver", "Unstoppable", "Above the Clouds")
_CACHE_V = 19           # bump when analyze.py changes what it computes (ui/src/cache.rs ANALYSIS_V follows it)


def _cfg() -> dict:
    return config.load()                                 # config.toml, then user.json (stviz/config.py)


# ------------------------------------------------------------------------------------- songs

def _song(arg: str | None, key: str = "preview_song") -> str:
    """--song may be a path or a title from songs_dir; without it, the song config.toml names under `key`."""
    if arg and Path(arg).is_file():
        return arg
    cfg = _cfg()
    songs = sorted(p for p in Path(cfg["songs_dir"]).iterdir() if p.suffix.lower() in (".mp4", ".m4a", ".flac", ".mp3", ".wav"))
    want = arg or cfg.get(key) or songs[0].stem
    hit = next((p for p in songs if p.stem.lower() == want.lower()), None)
    if hit is None:
        near = difflib.get_close_matches(want, [p.stem for p in songs], n=3)
        raise SystemExit(f'No song called "{want}".' + (f" Did you mean: {', '.join(near)}?" if near else ""))
    return str(hit)


def _key(path: str, *extra) -> str:
    st = Path(path).stat()
    raw = "|".join(map(str, (Path(path).resolve(), st.st_size, st.st_mtime_ns, _CACHE_V, *extra)))
    return hashlib.sha1(raw.encode("utf-8")).hexdigest()[:20]


def _atomic_write(path: Path, data: bytes) -> None:
    """Write to a temp file next to `path`, then rename: other processes never see half a file.
    If another process won the race (Windows refuses to replace a file that is open), keep theirs."""
    path.parent.mkdir(parents=True, exist_ok=True)
    fd, tmp = tempfile.mkstemp(dir=path.parent, suffix=".tmp")
    try:
        with os.fdopen(fd, "wb") as fh:
            fh.write(data)
        os.replace(tmp, path)
    except PermissionError:
        pass
    finally:
        if os.path.exists(tmp):
            os.unlink(tmp)


def _keep(path: Path, data) -> None:
    """data pickled to path, if the cache can take it: a full disk or a folder that cannot be written only costs the
    next run the analysis again, it never stops a picture or a render."""
    try:
        _atomic_write(path, pickle.dumps(data, protocol=pickle.HIGHEST_PROTOCOL))
    except (OSError, pickle.PicklingError):
        pass


def heard(song: str, trim: bool) -> Heard:
    """analyze.listen() of the song, kept on disk: one per song file (its path, size and age), analysis version and trim,
    for every frame rate and every drop list. Its PCM is kept for the waveform as float16, and it is handed out as kept,
    also the first time: a song's pictures are the same whether its analysis was just made or read."""
    path = CACHE / "analysis" / f"heard-{_key(song, 'heard', bool(trim))}.pkl"
    _prune(path.parent)
    h = _cached(path)
    if not isinstance(h, Heard):                        # missing, or written by an older version: listen again
        fresh = listen(decode(song), bool(trim))
        h = dataclasses.replace(fresh, _pcm=fresh._pcm.astype(np.float16), _lp=fresh._lp.astype(np.float16))
        _keep(path, h)
    return dataclasses.replace(h, _pcm=h._pcm.astype(np.float32), _lp=h._lp.astype(np.float32))


def analysis(song: str, fps: int, drops_at, find: bool, trim: bool, kept=None) -> Features:
    """The song's analysis on a video's frames at fps, with the settings given (a render passes its job's own): heard()
    (nearly all the work, once a song) and its drops on that (analyze.drop_part: a small file per drop list and drop
    finding on or off). So another drop list (the app's Drops sheet, the finder's own for its timeline) or another
    quality costs a fraction of a second, not a whole analysis.
    drops_at: the song's drops by ear (None: the finder's own); find: drop finding on or off; kept: the drops of the
    list that are still the finder's as it found them (kept_drops)."""
    h = heard(song, trim)
    path = CACHE / "analysis" / f"drops-{_drops_key(song, drops_at, find, trim, kept)}.pkl"
    part = _cached(path)
    if not (isinstance(part, dict) and "exact" in part):
        part = drop_part(h, drops_at, find, kept=kept)
        _keep(path, part)
    return with_drops(h, part=part, fps=fps)


def _drops_key(song: str, drops_at, find: bool, trim: bool, kept=None) -> str:
    pins_key = None if drops_at is None else tuple(str(x) for x in drops_at)   # [] (no drops) is not None (the finder's)
    return _key(song, bool(trim), bool(find), pins_key, *([tuple(sorted(kept.items()))] if kept else []))


def file_id(song: str) -> str:
    """The song file as it is now (its size and age): a snapshot of the finder's drops holds for this file only."""
    st = Path(song).stat()
    return f"{st.st_size}:{st.st_mtime_ns}"


def kept_drops(song: str, cfg: dict, drops_at) -> dict | None:
    """The drops of the song's list that are still the finder's own as it found them: the snapshot saved with the list
    when its drops were accepted (settings "found_drops", docs/AUDIO_TIMING_REVIEW.md 3), as analyze._drops_from takes
    it: {millisecond in the list: (start tick, end tick, the next found drop's start tick or None)}. Only its drops that
    are in drops_at, at that very millisecond and whose tick shows as it; None when there are none, or the snapshot was
    taken of another file (the song replaced since) or at another analysis rate."""
    snap = (cfg.get("found_drops") or {}).get(Path(song).stem)
    if not drops_at or not isinstance(snap, dict) or snap.get("rate") != RATE:
        return None
    try:
        if snap.get("file") != file_id(song):
            return None
    except OSError:
        return None
    listed = set()
    for x in drops_at:
        try:
            listed.add(ms_of(str(x).lower().replace("soft", "").strip()))
        except ValueError:
            pass
    out = {}
    for e in snap.get("drops") or []:
        try:
            q, tick, end, nxt = ms_of(e["t"]), e["tick"], e["end"], e.get("next")
        except (KeyError, TypeError, ValueError, AttributeError):
            continue
        ints = all(isinstance(v, int) and not isinstance(v, bool) for v in (tick, end)) and (nxt is None or isinstance(nxt, int) and not isinstance(nxt, bool))
        if ints and q in listed and 0 <= tick < end and round(tick * 1000 / RATE) == q:
            out[q] = (tick, end, nxt)
    return out or None


def features(song: str, fps: int = 60, pins="config", find: bool | None = None) -> Features:
    """analysis() with the settings in force (config.toml, then user.json).
    pins: the song's drops by ear; "config" = its list in the settings, None = none (what the finder finds alone).
    find: drop finding on or off; None = as the settings say."""
    at, find, trim, kept, _ = _analysis(song, pins, find)
    return analysis(song, fps, at, find, trim, kept)


def _analysis(song: str, pins, find) -> tuple:
    """(the drop list, drop finding on or off, trim, the finder's drops the list keeps as found, the cache key) that
    features() works with for this song now."""
    cfg = _cfg()
    trim = bool(cfg["timing"]["trim_silence"])
    at = cfg.get("drops", {}).get(Path(song).stem) if pins == "config" else pins
    kept = kept_drops(song, cfg, at) if pins == "config" else None
    find = bool(cfg["timing"].get("drops", True)) if find is None else find
    return at, find, trim, kept, _drops_key(song, at, find, trim, kept)


def analysis_key(song: str, fps: int = 60, pins="config", find: bool | None = None) -> str:
    """What features() is keyed by now: the song's file, its drop list and the settings that change the analysis (not
    the frame rate: every rate is projected from one analysis). While it is the same, so is the analysis (stviz.api
    stills keeps a song's between batches of pictures)."""
    return _analysis(song, pins, find)[4]


def _cached(path: Path):
    """What the pickle at path holds, None when there is none or it cannot be read (written by an older version). A file
    read is marked as used (its modified time), for _prune."""
    try:
        data = pickle.loads(path.read_bytes())
    except Exception:
        return None
    try:
        os.utime(path)
    except OSError:
        pass
    return data


_PRUNED = False
UNUSED_DAYS = 60


def _prune(folder: Path) -> None:
    """Once a run: the analyses no picture has read for UNUSED_DAYS days go (a song file replaced, a drop list left
    behind: each was the whole song again, 50 MB and more), and the half-written files of a run that was stopped."""
    global _PRUNED
    if _PRUNED:
        return
    _PRUNED = True
    now = time.time()
    try:
        entries = list(os.scandir(folder))
    except OSError:
        return
    for e in entries:
        try:
            age = now - e.stat().st_mtime
            if (e.name.endswith(".pkl") and age > UNUSED_DAYS * 86400) or (e.name.endswith(".tmp") and age > 86400):
                os.unlink(e.path)
        except OSError:                                 # being read or written just now: another time
            pass


def cover_art(song: str) -> Image.Image:
    """cover.load() with a disk cache."""
    path = CACHE / "covers" / f"{_key(song)}.png"
    try:
        return Image.open(path).convert("RGB")
    except OSError:
        pass
    img = cover.load(song)
    buf = io.BytesIO()
    img.save(buf, "PNG")
    _atomic_write(path, buf.getvalue())
    return img


@dataclasses.dataclass
class Song:
    path: str
    f: Features
    art: Image.Image

    @property
    def name(self) -> str:
        return Path(self.path).stem


def load_song(arg: str | None, fps: int, key: str = "preview_song") -> Song:
    path = _song(arg, key)
    return Song(path, features(path, fps), cover_art(path))


# ------------------------------------------------------------------------------------ render

def moments(f: Features) -> dict:
    """Three representative frames: a calm one, a mid-energy one, and a kick inside the first drop."""
    e, k, d, idx = f.s["energy"], f.s["kick"], f.s["drop"], np.arange(f.n)

    def pick(pool, pct):
        pool = pool if pool.any() else np.ones(f.n, bool)
        target = np.percentile(e[pool], pct)
        j = int(idx[pool][np.argmin(np.abs(e[pool] - target))])
        a, b = max(0, j - f.fps // 2), min(f.n, j + f.fps // 2)
        return a + int(np.argmax(k[a:b]))              # land on a hit so the reactive parts show

    quiet = (idx > 3 * f.fps) & (d < 0.01) & (f.s["level"] > 0.15)
    j = int((f.drops[0][0] + 5.0) * f.fps) if f.drops else int(np.argmax(e))
    a, b = max(0, j - f.fps), min(f.n, j + f.fps)
    return {"calm": pick(quiet, 20), "groove": pick(quiet, 80), "drop": a + int(np.argmax(k[a:b]))}


def _frame_index(f: Features, at: str) -> int:
    """A still's frame: one of moments(), or a time in seconds on its nearest frame (from its milliseconds, frame_at)."""
    m = moments(f)
    return m[at] if at in m else max(0, min(f.n - 1, frame_at(ms_of(at), 1000, f.fps)))


def _load(eng: Engine, sid: str):
    """eng.load with a per-engine cache: shader programs compile once."""
    cache = eng.__dict__.setdefault("_scenes", {})
    if sid not in cache:
        cache[sid] = eng.load(sid)
    return cache[sid]


def _ring(eng: Engine, world, a):
    """The ring layer for this world: --ring style|none|auto (the world's first), none with --no-disc."""
    if a.no_disc:
        return None
    return _load(eng, "circle_" + (world.rings[0] if a.ring == "auto" else a.ring))


def _pal_hex(song: Song, world, a) -> tuple[str, list[str]]:
    """(the palette in force, its five colours as hex): --palette's, with the song's own colours when a.tuning holds
    them (the app's stills: stviz.api still). Kept with the song (the last 32 asked for): working them out of the cover
    took 20 ms a picture."""
    name, tuning = _pal_name(world, a), getattr(a, "tuning", None)
    key, memo = (name, json.dumps(tuning, sort_keys=True)), song.__dict__.setdefault("_palettes", {})
    if key not in memo:
        if len(memo) >= 32:
            memo.pop(next(iter(memo)))
        memo[key] = cover.look_colors(song.art, name, tuning)
    name, cols = memo[key]
    return name, list(cols)


def _pal(song: Song, world, a) -> np.ndarray:
    return hex_to_linear(_pal_hex(song, world, a)[1])


def _pal_name(world, a) -> str:
    return world.meta.get("demo_palette", "static") if a.palette == "demo" else a.palette


def dress(eng: Engine, song: Song, a, *worlds) -> None:
    """Load this song's cover into the engine: u_art for disc_art(), and the cover sprite (unless --no-disc).
    worlds: the look, then the one its drops switch to, when there is one.
    Also the song's size (how hard its kicks hit), from its mood, as the pipeline sets it."""
    eng.song, eng.soft = song_size(song)
    eng.hit_soft = float(worlds[0].meta.get("hit_soft", 0.0)) if worlds and worlds[0] is not None else 0.0
    shown = [w for w in worlds if w is not None]                      # how a drop lands is what the last of them asks
    eng.ring_soft = float(shown[-1].meta.get("ring_soft", 0.0)) if shown else 0.0
    eng.ring_hold = max((float(w.meta.get("ring_hold", 0.0)) for w in shown), default=0.0)
    eng.react = cover.reacting(_cfg().get("react"), getattr(a, "tuning", None))   # Settings', or the song's own (stviz.api still)
    eng.cover_fit, eng.vignette, eng.cover_light = cover.framing(getattr(a, "tuning", None))   # how much of its cover shows, its vignette, its light
    back, spr = pictures(song, a, eng.h, *worlds)
    _show(eng, back, None if a.no_disc else spr)
    other = len(shown) > 1 and shown[1].meta.get("disc_art") != shown[0].meta.get("disc_art")
    eng.set_drop_art(pictures(song, a, eng.h, *shown[::-1])[0] if other else None)


def song_size(song: Song) -> tuple[float, float]:
    """(song_gain, song_soft) of the song's mood, worked out once a Song."""
    if not hasattr(song, "_gain"):
        from . import mood
        try:
            m = mood.place(mood.measure(song.f, song.art))
            gain, soft = song_gain(m), song_soft(m)
        except Exception:                                  # e.g. a cached analysis without the samples mood needs
            gain, soft = 1.0, 0.0
        object.__setattr__(song, "_gain", gain)
        object.__setattr__(song, "_soft", soft)
    return song._gain, song._soft


def pictures(song: Song, a, h: int, *worlds, memo: dict | None = None):
    """(the picture behind u_art, the disc's sprite) of the song's cover for this look, a frame h pixels high: cover.dress
    with the look's colours (a.palette, a.tuning), kept in memo (None: the song's own, the pictures made of its cover
    so far). Nothing of the engine: it may run on a thread (stviz.api makes a batch's other kind of picture ahead)."""
    meta = worlds[0].meta if worlds and worlds[0] is not None else {}
    memo = song.__dict__.setdefault("_dressed", {}) if memo is None else memo
    if meta.get("disc_art") == "emblem":                  # the channel look: the cover as backdrop, the emblem in the disc
        own = getattr(a, "tuning", None)
        name, cols = _pal_hex(song, worlds[0], a) if cover.recolored(own) else ("cover" if a.palette == "cover" else "emblem", None)
        return cover.dress(song.art, meta, name, cover_px(h, *worlds), cols, tuned=cover.recolored(own), disc=(own or {}).get("badge"), memo=memo,
                           equalizer=bool((own or {}).get("equalizer")), fit=cover.framing(own)[0])
    # The cover's square enlarged and the cover in the disc, or the badge the song picked: in the look's colours when
    # Settings have them so (cover.dress's badge_recolor and cover_recolor), so they are given.
    own = getattr(a, "tuning", None)
    name, cols = _pal_hex(song, worlds[0], a) if meta else ("cover", None)
    return cover.dress(song.art, meta, name, cover_px(h, *worlds), cols, tuned=cover.recolored(own), memo=memo,
                       disc=(own or {}).get("badge"))


def _show(eng: Engine, back, spr) -> None:
    """eng.set_art(back) and eng.set_cover(spr), each left out while the engine still holds that very picture: in a
    batch of pictures of one song the 2560-pixel cover goes to the graphics card once, not once a picture."""
    held = eng.__dict__.get("_shown", (None, None, None, None))
    if not (held[0] is back and held[1] is eng.art):
        eng.set_art(back)
    if not (held[2] is spr and held[3] is eng.cover):
        eng.set_cover(spr)
    eng._shown = (back, eng.art, spr, eng.cover)


def render_still(eng: Engine, f: Features, scene, i: int, pal, seed=0.37, ring=None, drop=None, drop_ring=None) -> Image.Image:
    mix = whole_drops(f) if drop else np.zeros(f.n, np.float32)
    draw = lambda j: eng.frame(f, j, scene, drop, float(mix[j]), pal=pal, seed=seed, circle=ring, circle_b=drop_ring)
    if scene.feedback or drop and drop.feedback:
        scene.reset()
        if drop:
            drop.reset()
        for j in range(max(0, i - PREROLL), i):
            draw(j)
    return Image.frombytes("RGB", (eng.w, eng.h), draw(i))


def shot(eng: Engine, song: Song, world, i: int, a, drop=None) -> Image.Image:
    """One frame as the video would show it: world + ring + cover for this song. drop: the look its drops switch to, with
    a.drop_ring for its ring."""
    dress(eng, song, a, world, *[drop] if drop else [])
    ring, drop_ring = _ring(eng, world, a), None
    if drop and not a.no_disc:
        drop_ring = _load(eng, "circle_" + (drop.rings[0] if a.drop_ring == "auto" else a.drop_ring))
    return render_still(eng, song.f, world, i, _pal(song, world, a), a.seed, ring, drop, None if drop_ring is ring else drop_ring)


def _engine(a, res="1280x720") -> Engine:
    w, h = map(int, (a.res or res).split("x"))
    return Engine(w, h, a.samples)


def _save(img: Image.Image, out: Path) -> None:
    out = Path(out)
    buf = io.BytesIO()                                   # whole or not at all: the app counts a file there as a picture
    if out.suffix.lower() in (".jpg", ".jpeg"):
        img.convert("RGB").save(buf, "JPEG", quality=90)
    else:
        img.save(buf, Image.registered_extensions().get(out.suffix.lower(), "PNG"))
    config.write_atomic(out, buf.getvalue())
    print(out)


def _label(im: Image.Image, text: str) -> Image.Image:
    """A small white label in the tile's top-left corner."""
    font = ImageFont.load_default(max(12, im.height // 22))
    ImageDraw.Draw(im).text((8, 6), text, fill=(255, 255, 255), font=font, stroke_width=2, stroke_fill=(0, 0, 0))
    return im


def _grid(tiles, labels, cols, tw, th, pad=26) -> Image.Image:
    """Labelled thumbnails in a grid, labels above the tiles."""
    font = ImageFont.load_default(17)
    img = Image.new("RGB", (tw * cols, (th + pad) * -(-len(tiles) // cols)), (8, 8, 10))
    d = ImageDraw.Draw(img)
    for k, (im, label) in enumerate(zip(tiles, labels)):
        x, y = (k % cols) * tw, (k // cols) * (th + pad)
        img.paste(im.resize((tw, th), Image.LANCZOS), (x, y + pad))
        d.text((x + 6, y + 4), label, fill=(235, 235, 235), font=font)
    return img


def _tiles(tiles, labels, cols, tw, th) -> Image.Image:
    """Thumbnails edge to edge, each with a small label on it: exactly cols*tw wide."""
    img = Image.new("RGB", (tw * cols, th * -(-len(tiles) // cols)), (8, 8, 10))
    for k, (im, label) in enumerate(zip(tiles, labels)):
        img.paste(_label(im.resize((tw, th), Image.LANCZOS), label), ((k % cols) * tw, (k // cols) * th))
    return img


def _ring_name(world, a) -> str:
    return "no disc" if a.no_disc else "ring " + (world.rings[0] if a.ring == "auto" else a.ring)


# ---------------------------------------------------------------------------------- commands

def _lyrics(eng: Engine, song: Song, world, a) -> None:
    """--lyrics file.lrc [--lyrics-style name]: the song's lyrics, as a render shows them."""
    if getattr(a, "lyrics", None):
        from . import lyrics as L
        lines = L.parse_lrc(Path(a.lyrics).read_text(encoding="utf-8-sig"), song.f.duration)
        eng.lyrics = L.Track(eng, lines, a.lyrics_style, _pal(song, world, a), world=world.meta.get("disc_art") != "emblem")
        eng.layout = L.LAYOUT


def still(a):
    song = load_song(a.song, a.fps)
    eng = _engine(a)
    world = _load(eng, a.scene)
    i = _frame_index(song.f, a.at)
    _lyrics(eng, song, world, a)
    img = shot(eng, song, world, i, a)
    _save(img, Path(a.out) if a.out else OUT / f"{a.scene}_{a.at}.png")
    print(f"  {song.name}, frame {i}, t={i / song.f.fps:.2f}s, {_ring_name(world, a)}, palette {_pal_name(world, a)}")


def strip(a):
    """One scene at several moments. --step 10 walks through the song (does it ever go empty?),
    --step 0.0167 shows consecutive frames (does anything pop?)."""
    song = load_song(a.song, a.fps)
    eng = _engine(a)
    world = _load(eng, a.scene)
    f, i0 = song.f, _frame_index(song.f, a.at)
    idx = [min(f.n - 1, i0 + round(k * a.step * f.fps)) for k in range(a.n)]
    tiles = [shot(eng, song, world, i, a) for i in idx]
    labels = [f"{a.scene} t={i / f.fps:.2f}s{' DROP' if f.s['drop'][i] > 0.5 else ''}" for i in idx]
    _save(_grid(tiles, labels, a.cols, 480, 270), Path(a.out) if a.out else OUT / f"strip_{a.scene}{a.tag}.png")


def review(a):
    """The art director's sheet: calm, groove and drop on one song, then the drop on three others."""
    cfg = _cfg()
    main = load_song(a.song or cfg.get("review_song"), a.fps, "review_song")
    others = [s.strip() for s in (a.others or REVIEW_OTHERS).split(",") if s.strip()][:3]
    eng = _engine(a)
    world = _load(eng, a.scene)
    tiles, labels = [], []
    m = moments(main.f)
    for at in ("calm", "groove", "drop"):
        tiles.append(shot(eng, main, world, m[at], a))
        labels.append(f"{at} - {main.name}")
    for name in others:
        s = load_song(name, a.fps)
        tiles.append(shot(eng, s, world, moments(s.f)["drop"], a))
        labels.append(f"drop - {s.name}")
    labels = [f"{l}  [{a.scene}, {_ring_name(world, a)}]" if k == 0 else l for k, l in enumerate(labels)]
    _save(_tiles(tiles, labels, 3, 640, 360), Path(a.out) if a.out else OUT / "review" / f"{a.scene}.jpg")


def covers(a):
    """The scene's drop on 8 songs with different cover colours."""
    eng = _engine(a)
    world = _load(eng, a.scene)
    tiles, labels = [], []
    for name in COVER_SONGS:
        s = load_song(name, a.fps)
        tiles.append(shot(eng, s, world, moments(s.f)["drop"], a))
        labels.append(s.name)
    _save(_tiles(tiles, labels, 4, 480, 270), Path(a.out) if a.out else OUT / "review" / f"{a.scene}_covers.jpg")


def sheet(a):
    song = load_song(a.song, a.fps)
    ids = a.scenes.split(",") if a.scenes else [k for k, m in manifest().items() if "main" in m["roles"]]
    m = moments(song.f)
    eng = _engine(a)
    tw, th, pad, font = 640, 360, 28, ImageFont.load_default(18)
    for page in range(0, len(ids), 5):
        rows = ids[page:page + 5]
        img = Image.new("RGB", (tw * 3, (th + pad) * len(rows)), (8, 8, 10))
        d = ImageDraw.Draw(img)
        for r, sid in enumerate(rows):
            world = _load(eng, sid)
            for c, (name, i) in enumerate(m.items()):
                im = shot(eng, song, world, i, a).resize((tw, th), Image.LANCZOS)
                img.paste(im, (c * tw, r * (th + pad) + pad))
                d.text((c * tw + 8, r * (th + pad) + 4), f"{sid}  [{_ring_name(world, a)}]  {name}  t={i / song.f.fps:.1f}s",
                       fill=(235, 235, 235), font=font)
        name = f"sheet_{a.tag}{'+'.join(rows)}.png" if a.scenes else f"sheet_{a.tag}{page // 5}.png"
        _save(img, Path(a.out) if a.out and len(ids) <= 5 else OUT / name)


def catalog(a):
    """One picture of every scene at the same moment of the song: previews/catalog_<at>.png."""
    song = load_song(a.song, a.fps)
    eng = _engine(a)
    i, tiles, labels = _frame_index(song.f, a.at), [], []
    for sid, meta in manifest().items():
        if "main" not in meta["roles"]:
            continue
        world = _load(eng, sid)
        tiles.append(shot(eng, song, world, i, a))
        labels.append(f"{sid}  [{_ring_name(world, a)}]")
    _save(_grid(tiles, labels, 5, 512, 288), Path(a.out) if a.out else OUT / f"catalog_{a.at}.png")


def matrix(a):
    """One scene in every named palette at one moment: finds the palettes a scene cannot carry."""
    song = load_song(a.song, a.fps)
    eng = _engine(a)
    world = _load(eng, a.scene)
    i, ring = _frame_index(song.f, a.at), _ring(eng, world, a)
    dress(eng, song, a, world)
    pals = palettes()
    tiles = [render_still(eng, song.f, world, i, pal, a.seed, ring) for pal in pals.values()]
    _save(_grid(tiles, [f"{a.scene} [{name}] {a.at}" for name in pals], 4, 480, 270),
          Path(a.out) if a.out else OUT / f"matrix_{a.scene}_{a.at}.png")


_LIN = ((np.arange(256) / 255.0) ** 2.2 * 200.0).astype(np.float32)     # 8 bit code -> cd/m2 on a 200 cd/m2 screen
_WTS = np.array([0.2126, 0.7152, 0.0722], np.float32)


def thumb(frame: bytes, w: int, h: int) -> np.ndarray:
    """A rendered frame (what Engine.frame returns) as [90, 160, 3] uint8, nearest neighbour.
    Plenty for statistics, and cheap enough to do on every frame of a real render."""
    return np.frombuffer(frame, np.uint8).reshape(h, w, 3)[(np.arange(90) * h) // 90][:, (np.arange(160) * w) // 160]


def _cells(v: np.ndarray) -> np.ndarray:
    """[90, 160] -> [144]: mean of each cell of a 16 x 9 grid."""
    return v.reshape(9, 10, 16, 10).mean((1, 3)).ravel()


def luminance_cells(px: np.ndarray) -> np.ndarray:
    """One row of flash_rate()'s input from a thumb(): luminance of a 16 x 9 grid, cd/m2."""
    return _cells(_LIN[px] @ _WTS)


def flash_rate(L: np.ndarray, fps: int, ceiling: float = 160.0) -> np.ndarray:
    """Per frame: wide flashes in the second that starts there. More than 3 fails.

    L: [frames, cells], luminance in cd/m2 on a 200 cd/m2 screen. The definition is the broadcast
    photosensitivity guideline (ITU-R BT.1702, Ofcom, WCAG 2.3.1): a flash is a pair of opposing
    changes of 20 cd/m2 or more whose darker state is below 160 cd/m2, and it counts when more
    than a quarter of the picture does it together. A pulse that travels across the picture is
    fine; the whole picture pumping on every kick is not.
    Swings are found per cell with hysteresis, so a rise spread over several frames counts once
    and swings alternate by construction. "Together" means within 0.1 s.
    """
    n, m = L.shape
    hi, lo, state = L[0].copy(), L[0].copy(), np.zeros(m, np.int8)      # state: direction of the cell's last swing
    ups, dns = np.zeros(n), np.zeros(n)                                 # share of the picture completing a swing
    for t in range(1, n):
        x = L[t]
        hi, lo = np.maximum(hi, x), np.minimum(lo, x)
        dn = (state >= 0) & (x <= hi - 20) & (x < ceiling)
        up = (state <= 0) & (x >= lo + 20) & (lo < ceiling) & ~dn
        ups[t], dns[t] = up.mean(), dn.mean()
        state = np.where(dn, -1, np.where(up, 1, state)).astype(np.int8)
        lo, hi = np.where(dn, x, lo), np.where(up, x, hi)

    def wide(share):                                                    # frames where a wide swing begins
        on = np.convolve(share, np.ones(max(3, round(0.1 * fps))), "same") > 0.25
        return np.concatenate([[False], on[1:] & ~on[:-1]])

    c = np.concatenate([[0.0], np.cumsum(wide(ups) | wide(dns))])
    return (c[np.minimum(np.arange(n) + fps, n)] - c[:n]) / 2           # two opposing swings make one flash


def qa(a):
    """Numbers for a whole song per scene, with its ring and the song's cover: what stills cannot
    show (empty stretches, fog, flashing). Renders at 640x360, 30 fps, 2 samples.

    luma   mean picture brightness 0..255 while the song is audible: mean, 5th and 95th percentile
    dark%  share of audible frames that are nearly black (mean < 6): the scene went empty
    fog%   share of frames where over a third of the picture is brighter than 200: washed out
    flash  worst second: flashes over a quarter of the picture (see flash_rate). Limit 3
    over%  share of the song above that limit. Must be 0
    red    the same count for flashes to or from saturated red, which the guideline limits separately
    jump   biggest change of the whole picture's mean luminance between two frames, cd/m2 of 200,
           outside the half second after a drop lands (the house flash). One frame of lightning
           is a single flash, so `flash` lets it through; this does not. Over 15 needs a look
    drop/x picture brightness inside drops divided by outside: a drop has to read as more
    title  mean brightness of the title corner (bottom-left 35 % x 18 %) during the first 10 s
    """
    fps = 30
    song = load_song(a.song, fps, "stress_song")          # the hardest-hitting song: the worst case for flashing
    f = song.f
    eng = Engine(640, 360, 2)
    print(song.name)
    ids = a.scenes.split(",") if a.scenes else [k for k, m in manifest().items() if "main" in m["roles"]]
    audible, in_drop = f.s["level"] > 0.15, f.s["drop"] > 0.5
    print(f"{'scene':10s} {'ring':7s} {'luma':>5s} {'p5':>5s} {'p95':>5s} {'dark%':>6s} {'fog%':>5s} {'flash':>6s} {'over%':>6s} {'red':>5s} {'jump':>5s} {'drop/x':>6s} {'title':>6s}")
    settled = (f.s["impact"] < 0.35)[1:] & (f.s["impact"] < 0.35)[:-1]
    for sid in ids:
        sc = _load(eng, sid)
        dress(eng, song, a, sc)
        pal, ring = _pal(song, sc, a), _ring(eng, sc, a)
        y, fog, title = np.empty(f.n), np.empty(f.n), np.empty(f.n)
        L, R = np.empty((f.n, 144), np.float32), np.empty((f.n, 144), np.float32)
        for i in range(f.n):
            px = thumb(eng.frame(f, i, sc, pal=pal, seed=a.seed, circle=ring), eng.w, eng.h)
            lum = px @ _WTS
            y[i], fog[i], title[i] = lum.mean(), (lum > 200).mean(), lum[-16:, :56].mean()
            rgb = _LIN[px]
            L[i] = _cells(rgb @ _WTS)
            red = rgb[..., 0] >= 0.8 * rgb.sum(-1)                                  # saturated red: R / (R + G + B) >= 0.8
            R[i] = _cells(np.where(red, np.maximum(rgb[..., 0] - rgb[..., 1] - rgb[..., 2], 0.0) * 1.6, 0.0))   # x320 on a 0..1 scale
        fl, rf = flash_rate(L, fps), flash_rate(R, fps, ceiling=np.inf)
        step = np.abs(np.diff(L.mean(1))) * settled
        ya = y[audible]
        ratio = y[in_drop & audible].mean() / max(y[~in_drop & audible].mean(), 1e-6) if in_drop.any() else float("nan")
        rname = ring.id.removeprefix("circle_") if ring else "-"
        print(f"{sid:10s} {rname:7s} {ya.mean():5.1f} {np.percentile(ya, 5):5.1f} {np.percentile(ya, 95):5.1f} "
              f"{100 * (ya < 6).mean():6.1f} {100 * (fog[audible] > 1 / 3).mean():5.1f} {fl.max():6.1f} "
              f"{100 * (fl > 3).mean():6.1f} {rf.max():5.1f} {step.max():5.1f} {ratio:6.2f} {title[:10 * fps].mean():6.1f}", flush=True)
        if a.where:                                        # the seconds to look at with `strip --at <t> --step 0.033`
            busy = np.flatnonzero(fl >= a.where)
            starts = busy[np.concatenate([[True], np.diff(busy) > fps])] if len(busy) else []
            print(f"           {a.where}+ flashes/s from: " + (", ".join(f"{s / fps:.1f}s" for s in starts) or "never")
                  + f"   biggest jump at {(int(np.argmax(step)) + 1) / fps:.2f}s", flush=True)


def clip(a):
    """The reference render loop. pipeline.py is this plus looks, fades, overlay and progress."""
    song = load_song(a.song, a.fps)
    f = song.f
    eng = _engine(a, "2560x1440")
    main, drop = _load(eng, a.scene), (_load(eng, a.drop) if a.drop else None)
    dress(eng, song, a, main, drop)
    ring = _ring(eng, main, a)
    mix = drop_mix(f) if drop else np.zeros(f.n, np.float32)
    pal = _pal(song, main, a)
    i0 = int(a.start * f.fps)
    i1 = min(f.n, i0 + int(a.dur * f.fps))
    out = Path(a.out) if a.out else OUT / f"{a.scene}{'+' + a.drop if a.drop else ''}.mp4"
    out.parent.mkdir(parents=True, exist_ok=True)
    for j in range(max(0, i0 - PREROLL), i0):          # warm up feedback history
        eng.frame(f, j, main, drop, mix[j], pal=pal, seed=a.seed, circle=ring)
    enc = open_encoder(str(out), eng.w, eng.h, f.fps, song.path, (i1 - i0) / f.fps, start=i0 / f.fps, crf=a.crf)
    t0 = time.time()
    for i in range(i0, i1):
        enc.stdin.write(eng.frame(f, i, main, drop, mix[i], pal=pal, seed=a.seed, circle=ring))
    enc.stdin.close()
    enc.wait()
    n = i1 - i0
    print(f"{out}  {n} frames in {time.time() - t0:.1f}s = {n / (time.time() - t0):.1f} fps")


def reel(a):
    """Every scene in one video, a few seconds each over the preview song, name in the corner:
    previews/showreel.mp4. The quickest way to judge the whole catalog in motion."""
    song = load_song(a.song, a.fps)
    f = song.f
    eng = _engine(a, "2560x1440")
    w, h = eng.w, eng.h
    ids = a.scenes.split(",") if a.scenes else [k for k, m in manifest().items() if "main" in m["roles"]]
    each = int((a.each or f.duration / len(ids)) * f.fps)
    n = min(f.n, each * len(ids))
    font = ImageFont.load_default(round(h * 0.028))
    out = Path(a.out) if a.out else OUT / "showreel.mp4"
    out.parent.mkdir(parents=True, exist_ok=True)
    enc = open_encoder(str(out), w, h, f.fps, song.path, n / f.fps, crf=a.crf)
    t0, sc, pal, ring = time.time(), None, None, None
    for i in range(n):
        if i % each == 0:                                  # hard cut to the next scene
            sc = _load(eng, ids[i // each])
            dress(eng, song, a, sc)
            pal, ring = _pal(song, sc, a), _ring(eng, sc, a)
            label = Image.new("RGBA", (w, h), (0, 0, 0, 0))
            ImageDraw.Draw(label).text((round(w * 0.02), round(h * 0.03)), f"{i // each + 1}/{len(ids)}  {sc.id}  [{_ring_name(sc, a)}]",
                                       fill=(255, 255, 255, 255), font=font, stroke_width=round(h * 0.003), stroke_fill=(0, 0, 0, 255))
            eng.set_overlay(label)
            if sc.feedback:                                # feedback scenes need history before they are shown
                for j in range(max(0, i - PREROLL), i):
                    eng.frame(f, j, sc, pal=pal, seed=a.seed, circle=ring)
        fade = min(1.0, (i % each + 1) / (0.25 * f.fps), (min(n, (i // each + 1) * each) - i) / (0.25 * f.fps))
        enc.stdin.write(eng.frame(f, i, sc, pal=pal, seed=a.seed, fade=fade, overlay=0.85, circle=ring))
    enc.stdin.close()
    enc.wait()
    print(f"{out}  {n} frames in {time.time() - t0:.1f}s = {n / (time.time() - t0):.1f} fps")


def bench(a):
    """ms per frame, world + ring + cover, at --res (default 2560x1440)."""
    song = load_song(a.song, a.fps)
    eng = _engine(a, "2560x1440")
    i = moments(song.f)["drop"]
    ids = a.scenes.split(",") if a.scenes else [k for k, m in manifest().items() if "main" in m["roles"]]
    print(f"{eng.w}x{eng.h}, {a.samples} samples")
    for sid in ids:
        sc = _load(eng, sid)
        dress(eng, song, a, sc)
        pal, ring = _pal(song, sc, a), _ring(eng, sc, a)
        eng.frame(song.f, i, sc, pal=pal, seed=0.37, circle=ring)
        eng.ctx.finish()
        t0 = time.time()
        for k in range(10):
            eng.frame(song.f, i + k, sc, pal=pal, seed=0.37, circle=ring)
        eng.ctx.finish()
        ms = (time.time() - t0) * 100
        print(f"  {sid:12s} {ms:7.1f} ms/frame  {1000 / ms:6.1f} fps  ({_ring_name(sc, a)})")


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = ap.add_subparsers(dest="cmd", required=True)

    def common(p):
        p.add_argument("--song")
        p.add_argument("--fps", type=int, default=60)
        p.add_argument("--res", help="WxH (default 1280x720; clip, reel and bench 2560x1440)")
        p.add_argument("--samples", type=int, default=4)
        p.add_argument("--palette", default="cover", help="cover (default), emblem (the channel's own colours), demo, or a palettes.json name")
        p.add_argument("--ring", default="auto", help="ring style (bars, wave, dots, scope, spikes), none, or auto: the world's first")
        p.add_argument("--no-disc", action="store_true", help="the world alone: no ring and no cover")
        p.add_argument("--seed", type=float, default=0.37)
        p.add_argument("--out", help="output file; .jpg writes JPEG quality 90")

    def cmd(name, fn, scene=False, **kw):
        p = sub.add_parser(name, description=fn.__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
        common(p)
        if scene:
            p.add_argument("scene")
        p.set_defaults(fn=fn, **kw)
        return p

    p = cmd("still", still, True); p.add_argument("--at", default="drop", help="calm, groove, drop or seconds")
    p.add_argument("--lyrics", help="an .lrc file: its lyrics on a Default look"); p.add_argument("--lyrics-style", default="karaoke")
    p = cmd("strip", strip, True)
    p.add_argument("--at", default="0"); p.add_argument("--step", type=float, default=10.0)
    p.add_argument("--n", type=int, default=16); p.add_argument("--cols", type=int, default=4); p.add_argument("--tag", default="")
    cmd("review", review, True).add_argument("--others", help=f'three other songs, default "{REVIEW_OTHERS}"')
    cmd("covers", covers, True)
    p = cmd("sheet", sheet); p.add_argument("--scenes"); p.add_argument("--tag", default="")
    cmd("catalog", catalog).add_argument("--at", default="drop")
    cmd("matrix", matrix, True).add_argument("--at", default="drop")
    p = cmd("clip", clip, True); p.add_argument("--drop")
    p.add_argument("--start", type=float, default=0.0); p.add_argument("--dur", type=float, default=20.0)
    p.add_argument("--crf", type=int, default=16)
    p = cmd("reel", reel); p.add_argument("--scenes"); p.add_argument("--each", type=float); p.add_argument("--crf", type=int, default=16)
    cmd("bench", bench).add_argument("--scenes")
    p = cmd("qa", qa); p.add_argument("--scenes"); p.add_argument("--where", type=float, help="also list when the flash rate reaches this")
    a = ap.parse_args()
    if a.ring != "auto" and not (ROOT / "shaders" / "scenes" / f"circle_{a.ring}.glsl").is_file():
        ap.error(f"--ring {a.ring}: no shaders/scenes/circle_{a.ring}.glsl")
    a.fn(a)


if __name__ == "__main__":
    main()
