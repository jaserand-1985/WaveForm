"""The song's album cover (config.toml [look] palette_source; docs/ART_DIRECTION.md section 3).

The old square-video pipeline baked each cover into the song file as its only video frame, so the
cover is that frame minus any black letterbox bars. It sits in the disc every world is built
around (sprite), worlds can reflect it (square -> Engine.set_art), and the video's five palette
colours can be taken from it (palette).
"""
from __future__ import annotations

import io
import os
import subprocess
from pathlib import Path

import numpy as np
from PIL import Image

from .gl import ROOT


def _art(song: str, cover: bool = False) -> Image.Image:
    """The badge, or (cover=True) the song file's first video frame, falling back to the badge."""
    if cover:
        r = subprocess.run(["ffmpeg", "-v", "error", "-i", song, "-frames:v", "1", "-f", "image2pipe", "-c:v", "png", "-"],
                           capture_output=True)
        if r.stdout:
            return Image.open(io.BytesIO(r.stdout))
    return emblem()

# linear sRGB <-> Oklab (Bjorn Ottosson). In Oklab "same hue, lighter" looks like the same colour,
# which is what rebuilding a cover's colours at the palette's lightness needs.
_M1 = np.array([[0.4122214708, 0.5363325363, 0.0514459929],
                [0.2119034982, 0.6806995451, 0.1073969566],
                [0.0883024619, 0.2817188376, 0.6299787005]])
_M2 = np.array([[0.2104542553, 0.7936177850, -0.0040720468],
                [1.9779984951, -2.4285922050, 0.4505937099],
                [0.0259040371, 0.7827717662, -0.8086757660]])
_M1I, _M2I = np.linalg.inv(_M1), np.linalg.inv(_M2)

# Oklab lightness and chroma of the five stops (background .. hot accent): the medians of the 16
# hand-made palettes in palettes.json, which every scene was tuned and flash-tested with. Only the
# hues come from the cover, so a cover palette is exactly as bright as a hand-made one.
_LC = ((0.09, 0.033), (0.37, 0.14), (0.70, 0.21), (0.82, 0.16), (0.95, 0.08))


def oklab(rgb) -> np.ndarray:
    """linear rgb (..., 3) -> Oklab (..., 3)"""
    return np.cbrt(np.asarray(rgb, np.float64) @ _M1.T) @ _M2.T


# An 8-bit code as linear light, (code / 255) ** 2.2, worked out once for each of the 256 codes: a picture is looked up
# in it (_decode) instead of raising millions of pixels to a power. The same numbers.
_DECODE = (np.arange(256, dtype=np.float64) / 255) ** 2.2


def _decode(img: Image.Image) -> np.ndarray:
    """An RGB picture as linear rgb (h, w, 3) float64: (np.asarray(img, np.float64) / 255) ** 2.2."""
    return _DECODE[np.asarray(img)]


def linear(lab) -> np.ndarray:
    """Oklab (..., 3) -> linear rgb (..., 3), not clipped"""
    return (np.asarray(lab, np.float64) @ _M2I.T) ** 3 @ _M1I.T


def crop(img: Image.Image) -> Image.Image:
    """RGB, with black letterbox bars around the picture cut off."""
    img = img.convert("RGB")
    lum = np.asarray(img).max(axis=2)
    rows, cols = np.flatnonzero(lum.max(axis=1) > 24), np.flatnonzero(lum.max(axis=0) > 24)
    return img.crop((cols[0], rows[0], cols[-1] + 1, rows[-1] + 1)) if len(rows) and len(cols) else img


def load(song: str) -> Image.Image:
    """The cover of a song file (its first video frame), or the emblem if it has no picture."""
    return crop(_art(song, cover=True))


def square(img: Image.Image) -> Image.Image:
    """RGB: the cover's centre square, what the disc shows (Engine.set_art, so worlds can reflect it)."""
    side = min(img.size)
    x, y = (img.width - side) // 2, (img.height - side) // 2
    return img.convert("RGB").crop((x, y, x + side, y + side))


def enlarge(sq: Image.Image, side: int = 2560) -> Image.Image:
    """The cover's square blown up to `side` pixels for worlds that show it large (orbit's ground is
    the cover at three and a half times its size, bokeh's backdrop fills the frame's height), for
    Engine.set_art. Plain resampling of a 560 or 1024 pixel cover is soft at that size ("really
    blurry when blown up"), so its edges are steepened as it grows, in steps of at most 2x: after
    each Lanczos step an unsharp mask about one source pixel wide, applied only where there is an
    edge (the covers come out of a video frame, and sharpening their flat areas brings up the
    codec's blocks), with every pixel held between the darkest and the brightest value in its
    neighbourhood. That limit keeps the edges crisp without halos or ringing. Nothing is
    invented: it is the same picture with firmer edges. A cover that is already big enough comes
    back unchanged."""
    from concurrent.futures import ThreadPoolExecutor
    from PIL import ImageFilter
    img = sq.convert("RGB")
    while img.width < side:
        k = min(2.0, side / img.width)
        n = int(round(img.width * k))
        up = img.resize((n, n), Image.Resampling.LANCZOS)
        r = 0.62 * k                                              # about one source pixel
        w = 2 * int(np.ceil(r)) + 1
        px = np.asarray(up)
        with ThreadPoolExecutor(max_workers=2) as pool:           # the blur (PIL) beside the two rank filters (numpy)
            blur = pool.submit(lambda: np.asarray(up.filter(ImageFilter.GaussianBlur(r))))
            lo8, hi8 = _rank(px, w, np.minimum), _rank(px, w, np.maximum)
            soft = blur.result()

        def rows(s: slice) -> np.ndarray:                         # each pixel's own arithmetic: any band of rows at a time
            a, lo, hi = px[s].astype(np.float32), lo8[s].astype(np.float32), hi8[s].astype(np.float32)
            span = hi8[s] - lo8[s]                                # the widest of the three channels' spreads
            t = np.clip((np.maximum(np.maximum(span[..., 0], span[..., 1]), span[..., 2])[..., None].astype(np.float32) - 14.0) / 40.0, 0.0, 1.0)
            edge = t * t * (3.0 - 2.0 * t)                        # 0 in flat areas and soft gradients, 1 on real edges
            out = a + 1.5 * edge * (a - soft[s].astype(np.float32))
            return np.clip(out, lo, hi).astype(np.uint8)          # lo and hi are 0..255 already
        img = Image.fromarray(_bands(rows, n))
    return img


def _bands(fn, h: int) -> np.ndarray:
    """fn(slice of rows) for the rows of an h-row picture, in bands on several threads (as _by_rows), joined."""
    k = max(1, min(8, (os.cpu_count() or 1) // 2, h // 64))
    cuts = np.linspace(0, h, k + 1).astype(int)
    parts = [slice(int(a), int(b)) for a, b in zip(cuts[:-1], cuts[1:])]
    if k == 1:
        return fn(parts[0])
    from concurrent.futures import ThreadPoolExecutor
    with ThreadPoolExecutor(max_workers=k) as pool:
        return np.concatenate(list(pool.map(fn, parts)))


def _rank(px: np.ndarray, w: int, pick) -> np.ndarray:
    """PIL's MinFilter(w) (pick np.minimum) or MaxFilter(w) (np.maximum) of an (h, w, 3) uint8 picture, the same numbers
    a tenth of the time: a row then a column at a time (exact for a minimum or a maximum), the edge pixels repeated
    outward as PIL's filter does (Image.expand)."""
    m = w // 2
    p = np.pad(px, ((m, m), (m, m), (0, 0)), mode="edge")
    h, wd = px.shape[:2]
    rows = p[:, :wd]
    for k in range(1, w):
        rows = pick(rows, p[:, k:k + wd])
    out = rows[:h]
    for k in range(1, w):
        out = pick(out, rows[k:k + h])
    return out


def sprite(img: Image.Image, diameter_px: int, rim: float = 0.3) -> Image.Image:
    """RGBA, premultiplied, (diameter_px + 2) square: the cover's centre square as a round disc of
    that diameter with one transparent pixel all round, a one-pixel soft edge and a darker rim, like
    the art under glass in the old halo (rim: how much darker; 0 for the emblem, whose own ring is its
    edge). Engine.set_cover draws it at u_disc."""
    d = int(diameter_px)
    radius, side = d / 2, d + 2
    sq = Image.new("RGB", (side, side))
    sq.paste(square(img).resize((d, d), Image.Resampling.LANCZOS), (1, 1))     # the disc spans the whole square
    yy, xx = np.mgrid[0:side, 0:side] + 0.5 - side / 2
    rr = np.hypot(xx, yy) / radius
    a = np.clip((1.0 - rr) * radius + 0.5, 0.0, 1.0)[..., None]           # one-pixel soft edge
    t = np.clip((rr - 0.8) / 0.2, 0.0, 1.0)[..., None]
    rgb = np.asarray(sq, np.float32) / 255 * (1.0 - rim * t * t * (3 - 2 * t))
    out = np.concatenate([rgb * a, a], axis=2)
    return Image.fromarray((np.clip(out, 0, 1) * 255 + 0.5).astype(np.uint8), "RGBA")


def _turn(x):
    """Angle wrapped to -pi..pi: the short way round the hue circle."""
    return np.angle(np.exp(1j * np.asarray(x)))


def _peak(H: np.ndarray, w: np.ndarray, away_from: float | None = None) -> tuple[float, float]:
    """(hue, height) of the highest pile of weight w on the hue circle, optionally at least 60 degrees
    from another hue. 5-degree bins, lightly smoothed; the hue is the weighted mean around the peak."""
    hist = np.bincount((H % (2 * np.pi) / (2 * np.pi) * 72).astype(int) % 72, weights=w, minlength=72)
    hist = sum(np.roll(hist, k) * v for k, v in ((-2, 1), (-1, 2), (0, 3), (1, 2), (2, 1)))
    centres = (np.arange(72) + 0.5) / 72 * 2 * np.pi
    if away_from is not None:
        hist = np.where(np.abs(_turn(centres - away_from)) > np.radians(60), hist, 0)
    k = int(np.argmax(hist))
    near = np.abs(_turn(H - centres[k])) < np.radians(15)
    return float(np.angle(np.sum(w[near] * np.exp(1j * H[near])))), float(hist[k])


def hues(img: Image.Image) -> tuple[float, float, float, float]:
    """(primary hue, second hue, shadow hue, vividness 0.05..1) of a picture, hues in radians on the
    Oklab circle. The two strongest hues by weight of chroma cubed, so a small vivid area beats a big
    dull one; the second is at least 60 degrees from the first, or the same when the picture has one
    colour. The shadow hue is that of its dark parts."""
    px = np.asarray(img.convert("RGB").resize((128, 128)), np.float64).reshape(-1, 3) / 255
    lab = oklab(px ** 2.2)
    L, C, H = lab[:, 0], np.hypot(lab[:, 1], lab[:, 2]), np.arctan2(lab[:, 2], lab[:, 1])
    lit = L > 0.25                                                 # near-black never decides a bright colour
    if not (C[lit] > 0.01).any():
        lit = np.ones_like(lit)
    hp, top = _peak(H, C ** 3 * lit)
    hs, second = _peak(H, C ** 3 * lit, away_from=hp)
    if second < 0.25 * top:
        hs = hp
    hb = _peak(H, C * (L < 0.4))[0] if (C * (L < 0.4)).sum() > 0 else hp
    return hp, hs, hb, float(np.clip(np.percentile(C[lit], 90) / 0.10, 0.05, 1.0))


def palette(img: Image.Image) -> list[str]:
    """Five colours in palettes.json format that match the cover. The bright stops take the cover's
    two strongest hues (hues(): a one-colour cover gives a one-colour palette, like "gold"), the
    background the hue of its shadows, the low stop the way between. A grey cover gives a grey palette."""
    hp, hs, hb, vivid = hues(img)
    return _stops((hb, hb + 0.5 * _turn(hp - hb), hp, hs, hs), vivid)   # the low stop: halfway, the short way round


def _stops(stop_hues, vivid: float = 1.0) -> list[str]:
    """Five hues (background .. hot accent) -> the five colours, at the house lightness and chroma (_LC)."""
    return [_fit_hex(light, c * vivid, hue) for (light, c), hue in zip(_LC, stop_hues)]


def _fit_hex(light: float, c: float, hue: float, step: float = 0.93, tries: int = 40, eps: float = 0.0) -> str:
    """One colour from its Oklab lightness, chroma and hue (radians) as "#rrggbb", with less chroma (times step) until
    it fits on screen (within eps). tune() takes finer steps and a hair of room: a colour at the screen's edge read
    back from "#rrggbb" is a rounding error past it, and 7 % less chroma for that was a visible change. ui/src/colors.rs
    does the same as tune(), step for step."""
    for _ in range(tries):
        lin = linear([light, c * np.cos(hue), c * np.sin(hue)])
        if lin.min() >= -eps and lin.max() <= 1 + eps:
            break
        c *= step
    return "#" + "".join(f"{round(255 * v ** (1 / 2.2)):02x}" for v in np.clip(lin, 0, 1))


def _hex_lab(hx: str) -> np.ndarray:
    """"#rrggbb" -> Oklab, read as the engine reads a palette (gl.hex_to_linear)."""
    return oklab((np.array([int(hx[i:i + 2], 16) for i in (1, 3, 5)], np.float64) / 255) ** 2.2)


# ------------------------------------------------------------------- the channel's own look
# (scene meta "disc_art": "emblem": the emblem sits in the disc, the cover is the faint backdrop)

# The badge's own two-tone gradient, hues in degrees on the Oklab circle: cyan on its left to violet on its right,
# through blue: WaveForm's own colours (#17DEE0 is 195.9, #D16BF1 is 317.7), which assets/badge.png is drawn in. A
# badge of one's own in other colours is laid into a cover's colours by where its hues sit on this same scale.
_EM_CYAN, _EM_VIOLET, _EM_SHADOW = 196.0, 318.0, 263.0


def emblem(own: str | None = None) -> Image.Image:
    """The badge in the disc of the Default looks, RGB and square: the picture chosen in Settings (config [look]
    badge), or WaveForm's own (assets/badge.png, drawn by tools/app_icon.py) when none is chosen or it cannot be read.
    A round one's own edge is the edge of the picture; a transparent one stands on black. own: the chosen picture as
    the render's settings say (a queued song keeps the one chosen with it); None: as config.toml and user.json say."""
    if own is None:
        own = _settings_badge()
    for path in ([Path(os.path.expanduser(own))] if own else []) + [ROOT / "assets" / "badge.png"]:
        try:
            img = Image.open(path)
            img.load()
        except OSError:
            continue
        if img.mode in ("RGBA", "LA", "P"):
            img = img.convert("RGBA")
            flat = Image.new("RGBA", img.size, (0, 0, 0, 255))
            img = Image.alpha_composite(flat, img)
        img = img.convert("RGB")
        side = min(img.size)                                       # the disc shows a square
        x, y = (img.width - side) // 2, (img.height - side) // 2
        return img.crop((x, y, x + side, y + side))
    raise OSError(f"no badge: {ROOT / 'assets' / 'badge.png'} is missing")


def _settings_badge() -> str:
    """The picture Settings chose for the Default looks' disc (config [look] badge); "" for WaveForm's own."""
    from . import config
    try:
        return str(config.load()["look"].get("badge") or "")
    except (OSError, ValueError):
        return ""


def _settings_recolor() -> tuple[bool, bool]:
    """Settings' colours of the middle (config [look] badge_recolor, cover_recolor): (a badge takes each look's
    colours, the song's cover does). The badge does unless switched off, the cover only when switched on."""
    from . import config
    try:
        look = config.load()["look"]
        return bool(look.get("badge_recolor", True)), bool(look.get("cover_recolor", False))
    except (OSError, ValueError):
        return True, False


def has_equalizer(badge: str | None = None) -> bool:
    """The badge (a picture's path; "" WaveForm's; None Settings') has an equalizer printed above and below its
    wordmark (_stacked_bars: the StaticTrapeze badge), so a song's Colors sheet can offer to play it."""
    try:
        return _stacked_bars(emblem(badge))
    except (OSError, ValueError):
        return False


def emblem_palette() -> list[str]:
    """The channel's own five colours, at the house lightness and chroma like every palette: the
    emblem's violet as the primary, its cyan as the bright second and the hot accent, over its
    deep blue shadows."""
    r = np.radians
    return _stops((r(_EM_SHADOW), r(290.0), r(_EM_VIOLET), r(_EM_CYAN), r(_EM_CYAN)))


def _in_gamut(L, C, H):
    """Oklab L, C, H arrays -> linear rgb, each colour's chroma taken down until it fits on screen (a tenth less at a
    time, 24 tries at most). After the first try only the colours still off the screen are worked out again: the
    others' chroma does not change, so neither does their colour."""
    cos, sin = np.cos(H), np.sin(H)
    lin = linear(np.stack([L, C * cos, C * sin], -1))
    flat = lin.reshape(-1, 3)
    L, cos, sin = np.ravel(L), np.ravel(cos), np.ravel(sin)
    C = np.ravel(C).copy()
    todo, sub = np.arange(len(C)), flat
    for _ in range(23):
        lo = np.minimum(np.minimum(sub[:, 0], sub[:, 1]), sub[:, 2])
        hi = np.maximum(np.maximum(sub[:, 0], sub[:, 1]), sub[:, 2])
        bad = (lo < -1e-4) | (hi > 1.0 + 1e-4)
        if not bad.any():
            break
        todo = todo[bad]
        C[todo] *= 0.9
        c = C[todo]
        sub = linear(np.stack([L[todo], c * cos[todo], c * sin[todo]], -1))
        flat[todo] = sub
    return np.clip(lin, 0.0, 1.0)


def recolor(img: Image.Image, like: Image.Image, hv: tuple | None = None) -> Image.Image:
    """The emblem in a cover's colours, so the two agree in one frame whatever the cover is. Every
    pixel keeps its lightness and its place in the emblem's own gradient (cyan on the left to violet
    on the right); the gradient is laid from the cover's second hue (where the cyan was) to its
    primary hue (where the violet was) instead, never more than 100 degrees apart, or, for a cover of
    one colour, 20 degrees either side of it. So the emblem's right half is the palette's primary
    and its left half the second colour, with any palette, and the bars round it are the same
    (shaders/scenes/emblem.glsl). A grey cover greys it. White stays white: a hue only shows where
    there is chroma. hv: hues() given (palette_hues(): a song's own colours), in place of the cover's."""
    hp, hs, _, vivid = hv if hv is not None else hues(like)
    d = float(_turn(hs - hp))

    def rows(px: np.ndarray) -> np.ndarray:
        lab = oklab(_decode(px))
        L, C, H = lab[..., 0], np.hypot(lab[..., 1], lab[..., 2]), np.arctan2(lab[..., 2], lab[..., 1])
        t = np.clip(_turn(H - np.radians(_EM_CYAN)) / np.radians(_EM_VIOLET - _EM_CYAN), -0.3, 1.3)   # 0 at the cyan end, 1 at the violet
        if abs(d) > 1e-6:
            H2 = hp + (1.0 - t) * float(np.clip(d, -np.radians(100.0), np.radians(100.0)))
        else:
            H2 = hp + (t - 0.5) * np.radians(40.0)
        lin = _in_gamut(L, C * (0.25 + 0.75 * vivid), H2)
        return (lin ** (1 / 2.2) * 255 + 0.5).astype(np.uint8)
    return Image.fromarray(_by_rows(rows, np.asarray(img.convert("RGB"))), "RGB")


def backdrop(img: Image.Image, colors: list[str], strength: float, size=(1920, 1080), fit: float = 0.0) -> Image.Image:
    """The cover as the backdrop of the channel look, 16:9: the whole of a wide cover, the middle
    band of a square one (it fills the frame's width), with its colours pulled toward the look's
    palette (strength 0..1: how far each colour's hue and chroma go to those of the palette stop of
    the same lightness). With the cover's own palette that only calms it; with the emblem's it brings
    every cover into the emblem's colours, so the two never clash.
    It is the picture itself, at full sharpness: how soft it is shown is the world's business. (A
    first version took the lettering out with a median and showed the rest far out of focus; the
    owner: "the background cover art is super blurry, make it less blurry".)
    fit: the song's own (tuning()'s "fit"): 0 as above; 1 the whole cover, black at its sides (a square one) or above
    and below it (one wider than the frame); between, part of each. Its edges inside the frame dissolve into the black."""
    img = img.convert("RGB")
    fill, whole = max(size[0] / img.width, size[1] / img.height), min(size[0] / img.width, size[1] / img.height)
    if fit > 0.0:
        k = fill + fit * (whole - fill)
        img = img.resize((max(1, round(img.width * k)), max(1, round(img.height * k))), Image.Resampling.LANCZOS)
    else:
        img = img.resize((max(size[0], round(img.width * fill)), max(size[1], round(img.height * fill))), Image.Resampling.LANCZOS)
    cw, ch = min(img.width, size[0]), min(img.height, size[1])         # what of it is in the frame
    x, y = (img.width - cw) // 2, (img.height - ch) // 2
    px = _by_rows(_toward(colors, strength), np.asarray(img.crop((x, y, x + cw, y + ch))))
    if (cw, ch) == tuple(size):
        return Image.fromarray(px, "RGB")

    def edge(n: int, inset: float) -> np.ndarray:
        """Weights along one side of it: 1, falling to 0 at an edge that is inside the frame, over as much of the frame
        as lies outside it there, at most FEATHER of the frame's height (the Default looks' own border at the frame's
        edges is about as wide)."""
        if inset < 1.0:
            return np.ones(n, np.float32)
        d = np.minimum(np.arange(n), np.arange(n)[::-1]) + 0.5
        t = np.clip(d / min(inset, FEATHER * size[1]), 0.0, 1.0).astype(np.float32)
        return t * t * (3.0 - 2.0 * t)
    m = edge(ch, (size[1] - ch) / 2)[:, None, None] * edge(cw, (size[0] - cw) / 2)[None, :, None]
    out = np.zeros((size[1], size[0], 3), np.uint8)
    X, Y = (size[0] - cw) // 2, (size[1] - ch) // 2
    out[Y:Y + ch, X:X + cw] = (px * m + 0.5).astype(np.uint8)
    return Image.fromarray(out, "RGB")


FEATHER = 0.26          # how far into a cover the edge of it that lies inside the frame dissolves (backdrop), of the frame's height


def _toward(colors: list[str], strength: float, vivid: bool = False):
    """fn(px) for _by_rows: each pixel's colour `strength` of the way to the colour of its lightness among `colors` (hex,
    darkest first), its lightness kept. backdrop(): its chroma then a little calmer. vivid (tint()): its hue from that
    blend, its chroma the blend of the two chromas, so a colour the other side of the wheel does not pass through grey
    (a red cover in cyan colours came out grey, (102, 110, 112), the first way)."""
    stops = oklab((np.array([[int(h[i:i + 2], 16) for i in (1, 3, 5)] for h in colors], np.float64) / 255) ** 2.2)

    def rows(px: np.ndarray) -> np.ndarray:
        lab = oklab(_decode(px))
        L = lab[..., 0]
        mine = np.hypot(lab[..., 1], lab[..., 2]) if vivid else None
        ta, tb = np.interp(L, stops[:, 0], stops[:, 1]), np.interp(L, stops[:, 0], stops[:, 2])   # the palette's colour at this lightness
        lab[..., 1] += strength * (ta - lab[..., 1])
        lab[..., 2] += strength * (tb - lab[..., 2])
        C, H = np.hypot(lab[..., 1], lab[..., 2]), np.arctan2(lab[..., 2], lab[..., 1])
        if vivid:
            C = mine + strength * (np.hypot(ta, tb) - mine)
        else:
            C *= 1.0 - 0.4 * strength                               # a palette stop is more vivid than a backdrop should be
        return (_in_gamut(L, C, H) ** (1 / 2.2) * 255 + 0.5).astype(np.uint8)
    return rows


def tint(img: Image.Image, colors: list[str], strength: float) -> Image.Image:
    """A picture laid into a look's five colours, as backdrop() lays the cover behind the Default looks: the song's
    cover in the middle of a look when Settings have it in each look's colours (config [look] cover_recolor). Every
    pixel keeps its lightness; its hue and chroma go `strength` of the way to those of the colour of the same
    lightness. The colours are taken darkest first: one picked by hand may be out of that order."""
    stops = sorted(colors, key=lambda h: float(_hex_lab(h)[0]))
    return Image.fromarray(_by_rows(_toward(stops, strength, vivid=True), np.asarray(img.convert("RGB"))), "RGB")


def _by_rows(fn, px: np.ndarray) -> np.ndarray:
    """fn(px) for an (h, w, 3) picture, worked out in bands of rows on several threads at once (numpy lets go of the
    interpreter while it works on arrays): each pixel's arithmetic is its own, so the picture is the same as in one go,
    in about a third of the time (half the processors, at most 8 threads)."""
    n = max(1, min(8, (os.cpu_count() or 1) // 2, len(px) // 64))
    if n == 1:
        return fn(px)
    from concurrent.futures import ThreadPoolExecutor
    with ThreadPoolExecutor(max_workers=n) as pool:
        return np.concatenate(list(pool.map(fn, np.array_split(px, n))))


def colors(art: Image.Image, palette_name: str) -> list[str] | None:
    """A look's five colours when they are taken from a picture: "cover" from the song's cover,
    "emblem" the channel's own. None for a palettes.json name."""
    return palette(art) if palette_name == "cover" else emblem_palette() if palette_name == "emblem" else None


MEMO_SIZE = 16          # pictures dress() keeps in a memo (a cover's backdrops, badges and sprites)


def _stacked_bars(mark: Image.Image) -> bool:
    """Look for evenly spaced dark gaps in a bank of LEDs on each side of a wordmark.

    Average across several columns so that isolated edges disappear. Measure
    the original mark once, independent of the size of the preview or video.
    """
    gray = mark.convert("L").resize((512, 512), Image.Resampling.LANCZOS)
    profile = np.asarray(gray)[:, 200:312].mean(axis=1)
    for rows in (profile[119:207], profile[305:393]):
        gap = np.minimum(rows[:-6], rows[6:]) - rows[3:-3]
        troughs = np.flatnonzero((gap[1:-1] > 15) & (gap[1:-1] > gap[:-2]) & (gap[1:-1] >= gap[2:]))
        spacing = np.diff(troughs)
        if np.count_nonzero((spacing >= 5) & (spacing <= 11)) < 5:
            return False
    return True


def _meter_colors(mark: Image.Image) -> tuple:
    """Sample the brightest ink on each side, after any palette change.

    One colour per side survives even when the live bars extend past the
    printed ones. Use a median to ignore isolated stars and white glints.
    """
    pixels = np.asarray(mark.resize((256, 256), Image.Resampling.BOX))

    def ink(columns):
        bank = pixels[58:106, columns, :3].reshape(-1, 3)
        peak = bank.max(axis=1)
        bright = bank[peak >= np.percentile(peak, 93)]
        return tuple(np.median(bright, axis=0) / 255.0)

    return ink(slice(70, 123)), ink(slice(140, 198))


def dress(art: Image.Image, meta: dict, palette_name: str, px: int, pal_colors: list[str] | None = None, badge: str | None = None,
          tuned: bool = False, disc: str | None = None, memo: dict | None = None, equalizer: bool = False, fit: float = 0.0,
          badge_recolor: bool | None = None, cover_recolor: bool | None = None):
    """What a world gets of a song's cover: (the picture behind u_art, the disc's sprite `px` across).
    Every world but one: the cover's square, enlarged, and the cover in the disc. The channel look
    (meta "disc_art": "emblem"): the cover as backdrop() and the emblem in the disc, in the cover's
    colours when the look's palette is "cover" (recolor), in its own otherwise.
    pal_colors: the look's five colours as hex (colors(), or the named palette's; None: worked out from palette_name).
    badge: emblem()'s own. tuned: pal_colors are the song's own colours (look_colors()): the emblem takes them,
    whatever their source.
    disc: the song's own choice for its middle (its tuning's "badge"): "cover" its cover, as it is; "waveform" WaveForm's
    badge; else a picture's path, in place of Settings' badge. None: Settings' in the channel look, the cover in a world.
    A world shows a badge only when the song picks one (the owner, 2026-12-15): in its disc, or, in a world that paints
    the cover itself (meta "cover": "world"), where it paints the cover.
    badge_recolor: a badge takes the look's colours in every look, as in the Default looks (recolor): the cover's hues
    (palette "cover"), a named palette's or the song's own; with WaveForm's own ("emblem", "Cyan and violet") it keeps
    its own. False: its own colours in every look. cover_recolor: the song's cover in the middle (the disc, and the
    picture a world shows of it) laid into the look's colours (tint()); False: as it is. None, either: as Settings say
    (config [look] badge_recolor, on unless switched off; cover_recolor, off unless switched on; the owner, 2026-12-20).
    The Default looks' backdrop is pulled into their colours either way.
    equalizer: the badge's printed equalizer plays the music: the song's own choice (its tuning's "equalizer", the Colors
    sheet; off unless chosen there: WaveForm is not only the owner's, and another badge with bars above and below its
    name must not get the StaticTrapeze layout). With it, a look whose meta has "disc_light" (Glasswing) or "disc_meter" (the other Default looks) gets
    the sprite's badge_light 2 for a badge with the printed bars (_stacked_bars), and its scene draws the meter (common.glsl)
    under the disc; without it, or for another badge, Glasswing lights the badge its own way (1) and the others not at all.
    memo: a dict kept with this cover (art) by a caller that dresses several looks of one song (stviz.preview: the app's
    pictures): each picture is made once and handed out again, the same object, while the arguments that made it are the
    same. The backdrop and the recoloured badge take a second or more each. It keeps the MEMO_SIZE used last: each
    colour tried in the app's Colors sheet makes another backdrop (6 MB).
    fit: how much of the cover the channel look's backdrop shows (backdrop(); the song's own, tuning()'s "fit"). A world
    gets it as u_cover_fit instead (gl.Engine.cover_fit): its picture here is the cover's square whatever it is."""
    memo = {} if memo is None else memo
    if badge_recolor is None or cover_recolor is None:            # Settings', read now: the keys need them
        said = _settings_recolor()
        badge_recolor = said[0] if badge_recolor is None else bool(badge_recolor)
        cover_recolor = said[1] if cover_recolor is None else bool(cover_recolor)

    def kept(key, make):
        if key in memo:
            memo[key] = memo.pop(key)                             # used last: the last to go
        else:
            memo[key] = make()
            while len(memo) > MEMO_SIZE:
                memo.pop(next(iter(memo)))
        return memo[key]

    def the_colors() -> tuple:
        return tuple(pal_colors) if pal_colors else tuple(look_colors(art, palette_name)[1])

    def the_cover():
        """(what its keys add, the picture): the song's cover as this look shows it, as it is or in the look's colours.
        Its own colours (palette "cover", not the song's own) only calm it, a quarter of the way, as backdrop() does with
        them; any others take it three quarters of the way, as backdrop() does with WaveForm's own."""
        if not cover_recolor:
            return (), art
        cols, k = the_colors(), 0.25 if palette_name == "cover" and not tuned else 0.75
        key = ("tint", cols, k)
        return key, kept(key, lambda: tint(art, list(cols), k))

    def the_badge(b: str):
        """(key, maker) of the badge b as this look shows it (badge_recolor). One key, one picture, in every look."""
        if not badge_recolor or (palette_name == "emblem" and not tuned):
            return ("badge", b, True), lambda: emblem(b)
        if tuned and pal_colors:
            cols = tuple(pal_colors)
            return ("badge", b, "tuned", cols), lambda: recolor(emblem(b), art, palette_hues(list(cols)))
        if palette_name == "cover":
            return ("badge", b, False), lambda: recolor(emblem(b), art)
        cols = the_colors()                                       # a named palette's
        return ("badge", b, "palette", cols), lambda: recolor(emblem(b), art, palette_hues(list(cols)))

    if meta.get("disc_art") != "emblem":
        if disc in (None, "cover"):
            ck, pic = the_cover()
            return kept(("big",) + ck, lambda: enlarge(square(pic))), kept(("sprite", px) + ck, lambda: sprite(pic, px))
        mine = "" if disc == "waveform" else disc
        key, make = the_badge(mine)
        mark = kept(key, make)
        if meta.get("cover") == "world":                          # a world that paints the cover itself (no disc) paints the badge in its place
            big = kept(("big", key), lambda: enlarge(mark))
        else:                                                     # a world with a disc keeps the cover behind it
            ck, pic = the_cover()
            big = kept(("big",) + ck, lambda: enlarge(square(pic)))
        return big, kept(("sprite of", key, px, False, False), lambda: sprite(mark, px, rim=0.0))
    own = palette_name != "cover"
    cols = tuple(pal_colors) if pal_colors else None
    back = kept(("backdrop", own, cols, fit), lambda: backdrop(art, pal_colors or (emblem_palette() if own else palette(art)), 0.75 if own else 0.25,
                                                               fit=fit))
    if disc == "cover":
        ck, pic = the_cover()
        return back, kept(("sprite", px) + ck, lambda: sprite(pic, px))
    if disc is not None:
        badge = "" if disc == "waveform" else disc
    if badge is None:                                             # Settings' badge, read now: the key needs its name
        badge = _settings_badge()
    key, make = the_badge(badge)
    mark = kept(key, make)
    lit = bool(meta.get("disc_light"))
    play = bool(meta.get("disc_light") or meta.get("disc_meter")) and bool(equalizer)

    def badge_sprite():
        img = sprite(mark, px, rim=0.0)
        if play and _stacked_bars(mark):
            img.info["badge_light"] = 2
            img.info["meter_colors"] = _meter_colors(mark)
        elif lit:
            img.info["badge_light"] = 1
        return img

    return back, kept(("sprite of", key, px, lit, play), badge_sprite)


# ------------------------------------------------------------------- a song's own colours
# user.json "colors": {title: {...}}, set in the app's Colours sheet (stviz.api colors). Every key may be left out:
#   "from":  "cover", "emblem" or a palettes.json name: the colours to start from, in place of the look's own
#   "hue":   degrees, -180..180: every colour turned that far round the Oklab hue circle, its lightness kept
#   "vivid": 0..2: every colour's chroma times this (0: grey, 1: as it is), its lightness kept
#   "stops": five "#rrggbb" or null, background to hot accent: a colour picked by hand, used as it is
#   "badge": what this song has in its middle in every look, in place of Settings' badge (the channel look) or the
#            cover (a world): "cover" the song's cover, "waveform" WaveForm's badge, or a picture's path (dress()'s disc)
#   "equalizer": true: the badge's printed equalizer plays this song's music in the Default looks (dress()'s equalizer;
#            only a badge with the bars, has_equalizer). Left out: off. The owner, 2026-12-14: under colours, off by default.
#   "react": how this song's picture reacts, in place of Settings' (config [react]): {"camera", "kick_light", "flash"},
#            each 0..2 times WaveForm's own (gl.HOUSE); one left out follows Settings (reacting()). Asked for with the
#            sheet: "'How the picture reacts' settings should also be allowed per song under 'colors'" (2026-12-11).
#   "fit":   0..1: how much of the cover a look that spreads it across the picture shows (meta "backdrop": the channel
#            looks' backdrop(), the worlds' cover_stage): 0 it fills the frame, its top and bottom cut, as the looks were
#            made; 1 the whole cover, black at its sides; between, part of each. The owner, 2026-12-15: "most art is
#            square and tops and bottoms get cut off a lot".
#   "vignette": 0..2: the look's own vignette times this (gl.Engine.vignette): 0 none, 1 as the look has it.
#   "brightness": 0..2: the cover's light in a look that spreads it behind (meta "backdrop"; gl.Engine.cover_light,
#            common.glsl art_soft) times this: 0 dark, 1 as the look has it. The owner, 2026-12-16: "can cover art
#            brightness settings be added to 'appearance' for styles that support it?"
# Turning and vividness keep each colour's lightness, so the flash and fog the looks were tested with hold; a colour
# picked by hand may be brighter (the render measures every video's flashes all the same). ui/src/colors.rs shows the
# same arithmetic in the app's swatches; tests/api_test.py and colors.rs's tests check the same examples.

def tuning(given) -> dict | None:
    """A song's own colours, checked and reduced to what changes something; None when nothing does. ValueError says
    what is wrong."""
    if given is None:
        return None
    if not isinstance(given, dict):
        raise ValueError("a song's colors must be a table")
    unknown = sorted(set(given) - {"from", "hue", "vivid", "stops", "badge", "equalizer", "react", "fit", "vignette", "brightness"})
    if unknown:
        raise ValueError(f"a song's colors have no {unknown[0]!r}: from, hue, vivid, stops, badge, equalizer, react, fit, "
                         "vignette or brightness")
    from .gl import palette_hex
    out: dict = {}
    src = given.get("from")
    if src is not None:
        names = palette_hex()
        if not isinstance(src, str) or (src not in ("cover", "emblem") and src not in names):
            raise ValueError(f'colors from "{src}": cover, emblem or one of {", ".join(names)}')
        out["from"] = src
    for key, lo, hi, same in (("hue", -180.0, 180.0, 0.0), ("vivid", 0.0, 2.0, 1.0), ("fit", 0.0, 1.0, 0.0), ("vignette", 0.0, 2.0, 1.0),
                              ("brightness", 0.0, 2.0, 1.0)):
        v = given.get(key, same)
        if isinstance(v, bool) or not isinstance(v, (int, float)) or not lo <= v <= hi:
            raise ValueError(f'"{key}" must be a number from {lo:g} to {hi:g}')
        if round(float(v), 3) != same:
            out[key] = round(float(v), 3)
    stops = given.get("stops")
    if stops is not None:
        ok = isinstance(stops, list) and len(stops) == 5 and all(
            s is None or (isinstance(s, str) and len(s) == 7 and s[0] == "#" and all(c in "0123456789abcdefABCDEF" for c in s[1:]))
            for s in stops)
        if not ok:
            raise ValueError('"stops" must be five colors, "#rrggbb" or null each')
        if any(stops):
            out["stops"] = [s.lower() if s else None for s in stops]
    badge = given.get("badge")
    if badge is not None:
        if not isinstance(badge, str) or not badge.strip() or len(badge) > 1024:
            raise ValueError('"badge" must be "cover", "waveform" or a picture\'s path')
        out["badge"] = badge.strip()
    react = given.get("react")
    if react is not None:
        if not isinstance(react, dict):
            raise ValueError('"react" must be a table: camera, kick_light, flash')
        bad = sorted(set(react) - set(REACTIONS))
        if bad:
            raise ValueError(f'"react" has no {bad[0]!r}: camera, kick_light or flash')
        mine = {}
        for key in REACTIONS:
            v = react.get(key)
            if v is None:
                continue                                      # follows Settings
            if isinstance(v, bool) or not isinstance(v, (int, float)) or not 0.0 <= v <= 2.0:
                raise ValueError(f'"react" {key} must be a number from 0 to 2')
            mine[key] = round(float(v), 2)                    # kept even at 1: it is this song's, whatever Settings say
        if mine:
            out["react"] = mine
    eq = given.get("equalizer", False)
    if not isinstance(eq, bool):
        raise ValueError('"equalizer" must be true or false')
    if eq:
        out["equalizer"] = True
    return out or None


# The reactions a song may have its own of (tuning()'s "react"), as config [react] names them.
REACTIONS = ("camera", "kick_light", "flash")


def recolored(t: dict | None) -> bool:
    """The song's own colours change its colours (not only its badge, its equalizer, how it reacts or its cover's fit,
    vignette and brightness)."""
    return bool(t and set(t) - {"badge", "equalizer", "react", "fit", "vignette", "brightness"})


def framing(t: dict | None) -> tuple[float, float, float]:
    """(fit, vignette, brightness) of a song's own colours (t, tuning()): how much of its cover a look spreads behind it
    shows, the look's vignette times what, and that cover's light times what. (0, 1, 1) as the looks were made."""
    t = t or {}
    return float(t.get("fit", 0.0)), float(t.get("vignette", 1.0)), float(t.get("brightness", 1.0))


def reacting(settings: dict | None, t: dict | None) -> dict:
    """How the song's picture reacts (gl.Engine.react): Settings' multipliers (config [react]), with the song's own
    (t, tuning()) in their place."""
    return {**(settings or {}), **((t or {}).get("react") or {})}


def song_tuning(cfg: dict, title: str) -> dict | None:
    """The song's own colours from the settings (user.json "colors"); a broken entry is said and left out, it does not
    stop a render."""
    try:
        return tuning((cfg.get("colors") or {}).get(title))
    except ValueError as e:
        import sys
        print(f"warning: {title}: its own colors are not used ({e})", file=sys.stderr)
        return None


def tune(base: list[str], t: dict | None) -> list[str]:
    """Five colours as hex after a song's own colours (t, from tuning(); its "from" is look_colors()'s)."""
    if not t:
        return [h.lower() for h in base]
    turn, vivid = float(np.radians(t.get("hue", 0.0))), float(t.get("vivid", 1.0))
    picked = list(t.get("stops") or []) + [None] * 5
    out = []
    for hx, mine in zip(base, picked):
        if mine:
            out.append(mine.lower())
        elif turn == 0.0 and vivid == 1.0:
            out.append(hx.lower())
        else:
            lab = _hex_lab(hx)
            out.append(_fit_hex(float(lab[0]), float(np.hypot(lab[1], lab[2])) * vivid, float(np.arctan2(lab[2], lab[1])) + turn,
                                step=0.98, tries=120, eps=1e-4))
    return out


def look_colors(art: Image.Image, palette_name: str, t: dict | None = None) -> tuple[str, list[str]]:
    """(the palette in force, the look's five colours as hex): the look's own (palette_name: "cover", "emblem" or a
    palettes.json name), or with the song's own colours (t, tuning()) their source in its place, then turned, made more
    or less vivid, and the colours picked by hand."""
    from .gl import palette_hex
    name = (t or {}).get("from") or palette_name
    return name, tune(colors(art, name) or palette_hex()[name], t)


def palette_hues(cols: list[str]) -> tuple[float, float, float, float]:
    """hues()'s answer read off five colours (the main and second stops, the background, how vivid the main is): the
    emblem in a song's own colours (recolor's hv). Two hues within 3 degrees are one, as a one-colour cover's are."""
    lab = [_hex_lab(h) for h in cols]
    hp, hs, hb = (float(np.arctan2(lab[k][2], lab[k][1])) for k in (2, 3, 0))
    if abs(float(_turn(hs - hp))) < np.radians(3.0):
        hs = hp
    return hp, hs, hb, float(np.clip(np.hypot(lab[2][1], lab[2][2]) / _LC[2][1], 0.05, 2.0))
