"""Lyrics in the video, on every look: the song's lines, timed, in one of four styles.

Where they come from: lyrics/<song title>.lrc in the engine folder (the app writes it; any LRC editor can too).

    [00:12.40]Take me to your light            a line starts at 12.4 s
    [00:16.90]<00:16.90>Every <00:17.30>signal <00:18.20>   word times (enhanced LRC), and when the line has been sung
    [00:21.00]                                  an empty line: a pause (the line before ends here)
    [offset:+250]                               every time 250 ms earlier ("+" shows lyrics sooner)

Word times read as other programs write them too (_words): a time after each word, one on each syllable, [00:17.30]
in the line, a first word without its own. A line ends where the next one starts, or when it has been sung and held
a moment, whichever is first: in a long instrumental stretch the screen is clear. Without word times the words are
spread over the time the line is sung, in proportion to their length.

The styles (config [look] lyrics_style, Settings in the app; the owner chose these three from draft videos):
  karaoke  the line being sung, large, filling with colour from left to right as it is sung; the next one under it,
           small and dim, which moves up when its turn comes
  highlight  karaoke's layout, but the line lights up whole when its turn comes: no fill that follows the singing
           (the owner: "a version of #1 that doesn't have the sing along animation and just highlights the whole line")
  rise     one line; each word rises into place and lights up as it is sung, then settles to white
  cinema   one line, quiet and lightly spaced, as written (capitals were "jarring"); a hairline under it draws itself
           out as the line is sung

To make room the figure (badge, spectrum, clock) rises and shrinks a little in a song with lyrics: LAYOUT, applied
by the engine to the Default looks (gl.Engine._disc_uniforms), unless Settings say not to (config [look] lyrics_room).
Everything is drawn in the final pass, after the grade, like the title card (shaders/post/composite.glsl), so the
text never blooms or smears.
"""
from __future__ import annotations

import math
import re
from dataclasses import dataclass, field
from pathlib import Path

import numpy as np
from PIL import Image, ImageFilter

from .text import Face, fit

STYLES = ("karaoke", "highlight", "rise", "cinema")
LAYOUT = (0.15, 0.85)          # the figure's lift (p units, + is up) and scale in a song with lyrics
GAP_CLEAR = 4.0                # a gap longer than this between lines clears the screen ...
PREVIEW = 1.5                  # ... and the next line shows this long before it starts
MAX_WORDS = 32                 # words per line the word styles animate one by one (the rest go with the last)
SCRIM = {"world": 0.42, "cinema": 0.30}   # how much a soft band at the bottom darkens the picture under the lyrics: on
                                          # the worlds (busy, bright floors and water) for every style, and for cinema

_TAG = re.compile(r"\[(\d+):(\d{1,2}(?:[.:]\d{1,3})?)\]")
_STAMP = re.compile(r"[<\[](\d+):(\d{1,2}(?:[.:]\d{1,3})?)[>\]]")    # a time in a line's text: <00:17.30>, or [00:17.30]
_META = re.compile(r"^\[([a-zA-Z#]+):(.*)\]\s*$")


@dataclass
class Lyric:
    t0: float
    t1: float
    text: str
    words: list[float] = field(default_factory=list)      # start of each word, seconds
    timed_words: bool = False                               # the file gave them (else estimated)
    end: float | None = None                                # when it has been sung, when the file says


def _secs(m: str, s: str) -> float:
    return int(m) * 60 + float(s.replace(":", "."))


def _words(rest: str, t: float) -> tuple[str, list[float], float | None]:
    """A line's text (after its time t) and, when the file times every word (enhanced LRC), each word's start and
    when the line has been sung; else [] and None. A time in the text times what follows it: a word, or a syllable
    within one (the word keeps its first); a time with no word after it, when the line has been sung. So the usual
    <00:16.90>Every <00:17.30>signal <00:18.20> reads, and so do a time after each word (Every<00:17.30> signal<00:18.20>),
    syllables (<00:16.90>Ev<00:17.05>ery), [00:17.30] in the line and a first word without its own (it starts with
    the line). Times that go backwards are not used: the words are spread instead."""
    words, starts, pending = [], [], None                       # pending: a time since the last word, for the next one
    for tok in rest.split():
        p = _STAMP.split(tok)                                   # text, minutes, seconds, text, ...
        bits, times = p[0::3], [_secs(m, s) for m, s in zip(p[1::3], p[2::3])]
        word = "".join(bits)
        if not word:                                            # times alone, between words or after the last
            pending = times[-1]
            continue
        lead = [x for j, x in enumerate(times) if not "".join(bits[:j + 1])]     # before its first letter
        tail = [x for j, x in enumerate(times) if not "".join(bits[j + 1:])]     # after its last: the next word's
        starts.append(lead[-1] if lead else pending)
        words.append(word)
        pending = tail[-1] if tail else None
    text = " ".join(words)
    if not words or not _STAMP.search(rest):
        return text, [], None
    starts[0] = t if starts[0] is None else starts[0]
    if None in starts or starts != sorted(starts):
        return text, [], None
    return text, starts, pending if pending is not None and pending >= starts[-1] else None


def parse_lrc(src: str, duration: float | None = None) -> list[Lyric]:
    """The lines of an LRC text, sorted, with their ends and word times."""
    offset = 0.0
    starts: list[tuple[float, str, list[float]]] = []
    for raw in src.replace("﻿", "").splitlines():
        line = raw.strip()
        meta = _META.match(line)
        if meta and not _TAG.match(line):
            if meta.group(1).lower() == "offset":
                try:
                    offset = float(meta.group(2)) / 1000.0
                except ValueError:
                    pass
            continue
        tags, pos = [], 0
        while (m := _TAG.match(line, pos)):
            tags.append(_secs(m.group(1), m.group(2)))
            pos = m.end()
        if not tags:
            continue
        text, words, end = _words(line[pos:], tags[0])
        for t in tags:
            starts.append((t, text, words, end) if len(tags) == 1 else (t, text, [], None))
    if outs_of(src):                                          # lines left out in the app's timing editor: not shown
        gone = {(l["t0"], l["text"]) for l in editor_lines(src) if l["out"] and l["t0"] is not None}
        starts = [s for s in starts if (round(s[0] - offset, 3), " ".join(s[1].split())) not in gone]
    starts.sort(key=lambda s: s[0])
    out: list[Lyric] = []
    for k, (t, text, words, end) in enumerate(starts):
        if not text:
            continue                                          # a pause: only ends the line before
        nxt = starts[k + 1][0] if k + 1 < len(starts) else (duration if duration else t + 8.0)
        n_words = len(text.split())
        if end is not None and end > t:                       # the file says when it has been sung
            sung = end - t
            hold = max(end + 1.5, t + 2.5)
        else:
            sung = max(1.6, 0.42 * n_words + 0.6)             # how long a line of n words takes to sing, about
            hold = t + max(sung * 1.5, 2.5)
        t1 = min(nxt, hold) if nxt - t > GAP_CLEAR + sung else nxt
        lyr = Lyric(t - offset, t1 - offset, text, end=None if end is None else end - offset)
        if words:
            lyr.words, lyr.timed_words = [w - offset for w in words], True
        else:
            lyr.words = _estimate(text, lyr.t0, min(lyr.t1, lyr.t0 + sung * 1.1))
        out.append(lyr)
    return out


_UNTIMED = re.compile(r"\[--:--(?:\.--)?\]")
_CHECK = re.compile(r"^\[check:(.*)\]\s*$", re.I)
_OUT = re.compile(r"^\[out:(.*)\]\s*$", re.I)
CHECKS = ("unheard", "odd", "moved")     # why a line's time is doubted: not heard clearly, timing looks odd, pushed later


def checks_of(src: str) -> dict[int, str]:
    """The lines an LRC's timing doubts, from its [check:3 unheard,7 moved] header: line number (from 1) -> reason."""
    out: dict[int, str] = {}
    for raw in src.splitlines():
        m = _CHECK.match(raw.strip())
        if m:
            for part in m.group(1).split(","):
                k, _, why = part.strip().partition(" ")
                if k.isdigit() and why.strip() in CHECKS:
                    out[int(k)] = why.strip()
    return out


def outs_of(src: str) -> set[int]:
    """The lines left out of the video (the app's timing editor: Leave out; a line too short to read, or sung over
    another), from an [out:3,7] header: line numbers from 1, as editor_lines counts them. They keep their time."""
    out: set[int] = set()
    for raw in src.splitlines():
        m = _OUT.match(raw.strip())
        if m:
            out.update(int(k) for k in (p.strip() for p in m.group(1).split(",")) if k.isdigit())
    return out


def editor_lines(src: str) -> list[dict]:
    """Every line of an LRC for the app's timing editor, in song order: {"t0": seconds | None (a line kept without a
    time, written [--:--.--]), "text", "words": word starts (only when the file times every word), "end": when it has
    been sung | None, "check": why its time is doubted | None, "out": left out of the video}. parse_lrc gives the same
    timed lines to the video, less the ones left out."""
    offset = 0.0
    out: list[dict] = []
    for raw in src.replace("﻿", "").splitlines():
        line = raw.strip()
        meta = _META.match(line)
        if meta and not _TAG.match(line):
            if meta.group(1).lower() == "offset":
                try:
                    offset = float(meta.group(2)) / 1000.0
                except ValueError:
                    pass
            continue
        tags, pos = [], 0
        if (m := _UNTIMED.match(line)):
            tags, pos = [None], m.end()
        while (m := _TAG.match(line, pos)):
            tags.append(_secs(m.group(1), m.group(2)))
            pos = m.end()
        tags = [t for t in tags if t is not None] or tags
        if not tags:
            continue
        text, words, end = _words(line[pos:], tags[0] or 0.0)
        if not text:
            continue
        if len(tags) != 1:
            words, end = [], None
        for t in tags:
            out.append({"t0": None if t is None else round(t - offset, 3), "text": text,
                        "words": [round(w - offset, 3) for w in words] if t is not None else [],
                        "end": None if end is None or t is None else round(end - offset, 3), "check": None, "out": False})
    if all(l["t0"] is not None for l in out):                 # a line said twice ([00:14][00:40]) goes in twice, in order
        out.sort(key=lambda l: l["t0"])
    for k, why in checks_of(src).items():
        if 1 <= k <= len(out):
            out[k - 1]["check"] = why
    for k in outs_of(src):
        if 1 <= k <= len(out):
            out[k - 1]["out"] = True
    return out


def _estimate(text: str, t0: float, t1: float) -> list[float]:
    """Word starts spread over [t0, t1) by length: a long word takes longer to sing."""
    words = text.split()
    weights = [len(re.sub(r"\W", "", w)) + 1.5 for w in words]
    total = sum(weights) or 1.0
    out, t = [], t0
    for wgt in weights:
        out.append(t)
        t += (t1 - t0) * wgt / total
    return out


def path_for(root: Path, title: str) -> Path:
    return Path(root) / "lyrics" / f"{title}.lrc"


def read_text_any(path: Path) -> str:
    """A text file from another program (an LRC from a lyrics editor): UTF-8 with or without its mark, UTF-16 with its
    mark (Notepad's "Unicode"), else Windows' code page for Western languages ("ANSI"), so that an é stays an é.
    Raises OSError only."""
    b = Path(path).read_bytes()
    if b[:2] in (b"\xff\xfe", b"\xfe\xff"):
        return b.decode("utf-16", errors="replace")
    try:
        return b.decode("utf-8-sig")
    except UnicodeDecodeError:
        return b.decode("cp1252", errors="replace")


def load(root: Path, title: str, duration: float | None = None) -> list[Lyric]:
    p = path_for(root, title)
    try:
        return parse_lrc(read_text_any(p), duration)
    except OSError:
        return []


# ------------------------------------------------------------------------------------------------ the pictures
def _smooth(x: float) -> float:
    x = min(max(x, 0.0), 1.0)
    return x * x * (3 - 2 * x)


def _srgb(lin) -> tuple[float, float, float]:
    return tuple(float(min(max(c, 0.0), 1.0)) ** (1 / 2.2) for c in lin)


@dataclass
class _Pic:
    tex: object               # the GL texture: R the letters, G a tight blur (shadow), B a wide blur (glow)
    w: int                    # its size in texture pixels (2x the screen size)
    h: int
    ink_w: float              # the letters' width on screen, pixels at scale 1
    words: list               # (x0, x1) of each word in texture u (0..1)
    left: float               # where the letters start, texture u
    base: float               # the first row's baseline, texture v (0 at the top)
    size: int                 # the letters' size on screen, pixels
    split: float = 0.0        # a long line on two rows: between them, texture v (0: one row)
    n0: int = 0               # the words on the first row


class Track:
    """A song's lyrics in one style, for one engine: the pictures of the lines (made when first needed) and what
    the final pass draws at each moment (bind)."""

    def __init__(self, eng, lines: list[Lyric], style: str, pal, font_path: str = "", world: bool = False):
        """world: the look is a world, not one of the Default looks (their cover backdrop is calm enough)."""
        self.eng, self.lines = eng, [l for l in lines if l.text.strip()]
        self.style = style if style in STYLES else STYLES[0]
        self.face = Face(font_path)
        pal = np.asarray(pal, np.float32)
        hot = 0.55 * pal[4] + 0.45 * pal[3] if len(pal) >= 5 else np.array([1.0, 0.8, 0.5])
        hot = hot / max(float(hot.max()), 1e-3)                # its hue at full brightness
        self.accent = _srgb(hot)                                # the shader lightens it for the letters, not for the glow
        self.pics: dict[tuple[int, str], _Pic] = {}
        self.scrim = max(SCRIM["world"] if world else 0.0, SCRIM["cinema"] if self.style == "cinema" else 0.0)
        self.world = world
        self.starts = np.array([l.t0 for l in self.lines]) if self.lines else np.zeros(0)

    # -- text pictures ------------------------------------------------------------------------------------------
    def _spec(self, role: str):
        """(size in px, weight, tracking em, upper case) of a role in this style."""
        h = self.eng.h
        return {
            "big": (round(0.050 * h), "SemiBold", 0.0, False),
            "small": (round(0.029 * h), "Regular", 0.01, False),
            "rise": (round(0.054 * h), "SemiBold", 0.0, False),
            "cinema": (round(0.039 * h), "Regular", 0.035, False),
        }[role]

    def pic(self, i: int, role: str) -> _Pic:
        key = (i, role)
        if key in self.pics:
            return self.pics[key]
        size, weight, tracking, upper = self._spec(role)
        text = self.lines[i].text.upper() if upper else self.lines[i].text
        max_w = {"small": 0.70 * self.eng.w}.get(role, 0.78 * self.eng.w)
        rows = fit(self.face, text, size, max_w, weight, tracking)
        scale = 2
        imgs, lefts, tops = [], [], []
        for row in rows:
            img, left, top = self.face.render(row, scale=scale, pad=1.0)
            imgs.append(img)
            lefts.append(left)
            tops.append(top)
        if len(imgs) == 1:
            mask, line_rows = imgs[0], rows
        else:                                                  # two rows, centred, the second's baseline 1.18 em lower
            y2 = tops[0] + round(1.18 * rows[0].size * scale) - tops[1]
            W = max(im.width for im in imgs)
            H = max(imgs[0].height, y2 + imgs[1].height)
            mask = Image.new("L", (W, H), 0)
            mask.paste(imgs[0], ((W - imgs[0].width) // 2, 0))
            mask.paste(imgs[1], ((W - imgs[1].width) // 2, y2), imgs[1])
            line_rows = rows
        # The words' spans in u, for karaoke's fill and rise: the first row's, then a wrapped line's second row's
        row0 = line_rows[0]
        off = (mask.width - imgs[0].width) // 2 + lefts[0]
        words = [((off + x0 * scale) / mask.width, (off + x1 * scale) / mask.width) for _, _, x0, x1 in row0.words]
        if len(line_rows) > 1:                                 # the second row's words follow on
            off2 = (mask.width - imgs[1].width) // 2 + lefts[1]
            words += [((off2 + x0 * scale) / mask.width, (off2 + x1 * scale) / mask.width) for _, _, x0, x1 in line_rows[1].words]
        cov = np.asarray(mask, np.float32) / 255.0
        tight = np.asarray(mask.filter(ImageFilter.GaussianBlur(0.055 * size * scale)), np.float32) / 255.0
        tight = np.clip(tight * 2.0, 0, 1)
        glow = lambda im: np.asarray(im.filter(ImageFilter.GaussianBlur(0.26 * size * scale)), np.float32) / 255.0
        split = tops[0] + rows[0].ascent * scale + 0.34 * rows[0].size * scale     # between a wrapped line's two rows
        n0 = len(row0.words)
        if role == "rise" and words:
            # Each word glows on its own as it is sung: B holds the glow of the 1st, 3rd, 5th ... word, A of the 2nd,
            # 4th ... So a word's glow never carries its neighbours' (one not shown yet would show through it), and
            # nothing has to be cut out of a shared glow, which is what drew boxes round the words.
            halves = [Image.new("L", mask.size, 0), Image.new("L", mask.size, 0)]
            for j, (u0, u1) in enumerate(words):
                x0, x1 = max(int(u0 * mask.width) - 2, 0), min(int(u1 * mask.width) + 3, mask.width)
                y0, y1 = (0, mask.height) if len(line_rows) == 1 else ((0, int(split)) if j < n0 else (int(split), mask.height))
                halves[j % 2].paste(mask.crop((x0, y0, x1, y1)), (x0, y0))
            even, odd = glow(halves[0]), glow(halves[1])
            top = max(float(even.max()), float(odd.max()), 1e-3)
            rgba = np.dstack([cov, tight, np.clip(even / top, 0, 1), np.clip(odd / top, 0, 1)])
        else:
            wide = glow(mask)
            rgba = np.dstack([cov, tight, np.clip(wide / max(float(wide.max()), 1e-3), 0, 1), np.ones_like(cov)])
        tex = self.eng.ctx.texture((mask.width, mask.height), 4, (rgba * 255 + 0.5).astype(np.uint8).tobytes())
        tex.build_mipmaps()
        import moderngl
        tex.filter = (moderngl.LINEAR_MIPMAP_LINEAR, moderngl.LINEAR)
        tex.repeat_x = tex.repeat_y = False
        tex.anisotropy = 8.0
        ink = max(r.width for r in line_rows)
        base = (tops[0] + rows[0].ascent * scale) / mask.height
        left = ((mask.width - imgs[0].width) // 2 + lefts[0]) / mask.width     # the first letter's left edge, u
        p = _Pic(tex, mask.width, mask.height, ink, words, left, base, rows[0].size,
                 split / mask.height if len(line_rows) > 1 else 0.0, n0)
        self.pics[key] = p
        if len(self.pics) > 14:                                # a song's worth of lines need not stay in video memory
            old = next(iter(self.pics))
            if old != key:
                self.pics.pop(old).tex.release()
        return p

    def release(self) -> None:
        """Frees the line pictures' textures, for an engine that goes on without this track (stviz.api stills keeps its
        engine from one batch of pictures to the next; a closed engine frees them anyway)."""
        for p in self.pics.values():
            p.tex.release()
        self.pics.clear()

    # -- the moment -------------------------------------------------------------------------------------------
    def at(self, t: float) -> tuple[int, int]:
        """(the line being sung or last sung, the next one): indices, -1 for none."""
        k = int(np.searchsorted(self.starts, t, side="right")) - 1
        return k, k + 1 if k + 1 < len(self.lines) else -1

    def presence(self, t: float) -> float:
        """0..1: how much of the screen's bottom the lyrics hold now (the title card gives way to them)."""
        if not self.lines:
            return 0.0
        first = self.lines[0].t0
        return _smooth((t - (first - 1.2)) / 1.0)

    def _fill(self, lyr: Lyric, pic: _Pic, t: float) -> tuple[float, float]:
        """How far along the line (texture u) the singing is at t, through each word as it is sung: on its first row,
        and on the second of a line wrapped on two, which fills once the first has. The last word fills until the line
        has been sung, when the file says (a held note)."""
        n = min(len(lyr.words), len(pic.words))
        if n == 0:
            return (1.0, 1.0) if t >= lyr.t0 else (0.0, 0.0)
        if t < lyr.words[0]:
            return pic.words[0][0] - 0.002, 0.0
        for k in range(n):
            w0 = lyr.words[k]
            if k + 1 < n:
                w1 = lyr.words[k + 1]
            else:
                w1 = min(lyr.t1, lyr.end if lyr.end is not None and lyr.end > w0 else w0 + 0.6 + 0.08 * len(lyr.text.split()[k]))
            if t < w1:
                a = _smooth((t - w0) / max(w1 - w0, 1e-3)) * 0.85 + 0.15 * min(max((t - w0) / max(w1 - w0, 1e-3), 0), 1)
                u = pic.words[k][0] + a * (pic.words[k][1] - pic.words[k][0])
                return (u, 0.0) if k < pic.n0 else (1.0, u)
        return 1.0, 1.0

    def bind(self, prog, t: float, u: dict, disc: tuple) -> None:
        """Sets the final pass's lyrics uniforms (and binds up to three line pictures) for time t."""
        from .gl import _set
        w, h = self.eng.w, self.eng.h
        slots = []                                             # (pic, cx, cy, sx, sy, alpha, fill (karaoke: each row's), mode, words)
        kick = float(u.get("kick", 0.0)) * float(u.get("big", 1.0))
        impact = float(u.get("impact", 0.0))
        k, nxt = self.at(t)
        cur = self.lines[k] if k >= 0 else None
        style = self.style
        lift = -0.0035 * h * kick if style in ("karaoke", "highlight", "rise") else 0.0

        def visible(lyr: Lyric) -> float:                      # a line's own fade in and out
            return _smooth((t - (lyr.t0 - 0.10)) / 0.22) * _smooth((lyr.t1 + 0.18 - t) / 0.30)

        small = self._spec("small")[0] / self._spec("big")[0]
        if style in ("karaoke", "highlight"):
            whole = style == "highlight"                        # the line lights up whole (mode 5), not as it is sung
            y_cur, y_next = 0.868 * h, 0.936 * h
            if k - 1 >= 0:                                      # the line before: leaves upwards as this one takes its place
                prev = self.lines[k - 1]
                o = _smooth((t - prev.t1) / 0.28)
                if o < 1.0 and t >= prev.t0:
                    slots.append((self.pic(k - 1, "big"), w / 2, y_cur - 0.045 * h * o + lift, 1.0, 1.0, 1.0 - o, 1.0, 5 if whole else 1, None))
            if cur is not None and t < cur.t1 + 0.3:
                p = self.pic(k, "big")
                m = _smooth((t - cur.t0) / 0.32)                # it was the small line under: it moves up and grows into place
                o = _smooth((t - cur.t1) / 0.28)                # after it is sung (and before a pause) it leaves upwards
                s = small + (1 - small) * m
                y = y_next + (y_cur - y_next) * m - 0.045 * h * o
                if whole:                                       # lit as its turn comes, in a fifth of a second
                    slots.append((p, w / 2, y + lift, s, s, (0.55 + 0.45 * m) * (1 - o), _smooth((t - cur.t0 + 0.04) / 0.20), 5, None))
                else:
                    slots.append((p, w / 2, y + lift, s, s, (0.55 + 0.45 * m) * (1 - o), self._fill(cur, p, t), 1, None))   # (row 1, row 2)
            if nxt >= 0:                                        # the line after: small and dim under it
                lyr = self.lines[nxt]
                together = cur is not None and lyr.t0 - cur.t1 < GAP_CLEAR
                appear = cur.t0 + 0.12 if together else lyr.t0 - PREVIEW
                a = 0.55 * _smooth((t - appear) / 0.35)
                if a > 0.002 and t < lyr.t0:
                    slots.append((self.pic(nxt, "big"), w / 2, y_next, small, small, a, 0.0, 2, None))
        elif style == "rise":
            y = 0.884 * h
            for idx in (k, nxt):
                if idx < 0:
                    continue
                lyr = self.lines[idx]
                if t < lyr.t0 - 0.2 or t > lyr.t1 + 0.5:
                    continue
                p = self.pic(idx, "rise")
                out_m = _smooth((t - (lyr.t1 - 0.05)) / 0.20)     # leaving: lifts and fades, out of the next one's way
                words = []
                for j, (x0, x1) in enumerate(p.words[:MAX_WORDS]):
                    ws = lyr.words[j] if j < len(lyr.words) else (lyr.words[-1] if lyr.words else lyr.t0)
                    r = _smooth((t - (ws - 0.06)) / 0.22)
                    g = math.exp(-max(t - ws, 0.0) / 0.5) * r
                    row = 2.0 if j >= p.n0 else 0.0               # a wrapped line's second row: 2 further on, as the shader looks
                    words.append((x0 + row, x1 + row, r, g))
                slots.append((p, w / 2, y + lift - out_m * 0.065 * h, 1.0, 1.0, 1.0 - out_m, 0.0, 3, words))
        elif style == "cinema":
            y = 0.880 * h
            for idx in (k - 1, k, nxt):
                if idx < 0:
                    continue
                lyr = self.lines[idx]
                follows = idx > 0 and lyr.t0 - self.lines[idx - 1].t1 < 0.3
                a = _smooth((t - (lyr.t0 + 0.02 if follows else lyr.t0 - 0.30)) / 0.36) * (1.0 - _smooth((t - (lyr.t1 - 0.22)) / 0.22))
                if a <= 0.002:
                    continue
                p = self.pic(idx, "cinema")
                grow = 1.0 + 0.03 * (1.0 - _smooth((t - (lyr.t0 - 0.30)) / 0.7))   # the spacing settles as it comes in
                along = _smooth((t - lyr.t0) / max(lyr.t1 - lyr.t0, 0.5))
                slots.append((p, w / 2, y, grow, 1.0, a, along, 4, None))

        slots = slots[:3]
        units = (6, 7, 8)
        params = {}
        for n in range(3):
            if n < len(slots):
                p, cx, cy, sx, sy, alpha, fill, mode, words = slots[n]
                fill, fill2 = fill if isinstance(fill, tuple) else (fill, fill)
                p.tex.use(units[n])
                params[f"u_lb{n}"] = (float(cx), float(cy), float(p.w / 4.0), float(p.h / 4.0))   # half size on screen: 2x texture
                params[f"u_lk{n}"] = (float(sx), float(sy), float(max(min(alpha, 1.0), 0.0)), float(fill))
                # cinema: where its hairline goes, pixels under the picture's centre (under the baseline, clear of g, p, y)
                rule = (p.base - 0.5) * p.h / 2.0 + 0.42 * p.size if mode == 4 else 0.0
                params[f"u_lm{n}"] = (float(mode), float(p.left), float(p.ink_w), float(rule))
                if mode == 1:                                   # karaoke: a line on two rows, the second's fill under split
                    params[f"u_lm{n}"] = (1.0, float(2.0 * p.size / p.w), float(p.split), float(fill2))   # (one em in u)
                if words and n < 2:
                    arr = np.zeros((MAX_WORDS, 4), np.float32)
                    for j, wd in enumerate(words[:MAX_WORDS]):
                        arr[j] = wd
                    m = prog.get(f"u_lw{n}", None)
                    if m is not None:
                        m.write(arr.tobytes())
                    em = 2.0 * p.size / p.w                     # one em in texture u (the picture is at 2x)
                    params[f"u_lm{n}"] = (float(mode), float(em), float(p.split), float(min(len(words), MAX_WORDS)))
            else:
                self.eng.black.use(units[n])
                params[f"u_lk{n}"] = (1.0, 1.0, 0.0, 0.0)
                params[f"u_lm{n}"] = (0.0, 0.0, 0.0, 0.0)
        # The band comes in before the first line and goes after the last: not on and off with each line, which was a step
        scrim = self.scrim * (_smooth((t - (self.lines[0].t0 - 1.2)) / 1.0) * _smooth((self.lines[-1].t1 + 1.5 - t) / 1.5)
                              if self.lines else 0.0)
        band = (0.72 * h, 0.96 * h) if self.world else (0.80 * h, 1.0 * h)
        _set(prog, u_lyr_on=1.0 if slots or scrim > 0.002 else 0.0, u_lyr_accent=self.accent,
             u_lyr_glow=float(0.55 + 0.6 * kick + 1.2 * impact), u_lyr_scrim=float(scrim), u_lyr_band=band, **params)


if __name__ == "__main__":                                  # a self-check of the file format: python -m stviz.lyrics
    src = """[ti:Test]
[offset:+500]
[00:10.00]First line here
[00:14.00][00:40.00]Said twice
[00:18.00]<00:18.00>Timed <00:18.50>words <00:19.25>here
[00:21.00]
[00:30.00]After a pause
"""
    ls = parse_lrc(src, 60.0)
    assert [round(l.t0, 2) for l in ls] == [9.5, 13.5, 17.5, 29.5, 39.5], [l.t0 for l in ls]    # +500 ms: sooner
    assert ls[0].t1 == 13.5 and not ls[0].timed_words and len(ls[0].words) == 3                 # ends where the next starts
    assert ls[2].timed_words and [round(w, 2) for w in ls[2].words] == [17.5, 18.0, 18.75]      # word times kept
    assert ls[2].t1 == 20.5                                                                   # the empty line ends it
    assert ls[1].words == sorted(ls[1].words) and ls[1].words[0] == ls[1].t0                   # estimated, in order
    assert ls[-1].t1 < 60.0 - 5                                                               # cleared after it is sung
    # the app's timing editor: every line in song order, with the ones kept without a time, and its doubts
    hand = """[ti:Test]
[re:WaveForm, timed by hand]
[check:2 moved,3 unheard]
[00:05.00]<00:05.00>One <00:05.50>two <00:06.20>
[00:08.00]Three four
[--:--.--]Not yet timed
[00:12.00]Five
"""
    ed = editor_lines(hand)
    assert [l["t0"] for l in ed] == [5.0, 8.0, None, 12.0], ed
    assert ed[0]["words"] == [5.0, 5.5] and ed[0]["end"] == 6.2 and ed[1]["words"] == [] and ed[1]["end"] is None, ed
    assert [l["check"] for l in ed] == [None, "moved", "unheard", None], ed
    assert [l.text for l in parse_lrc(hand)] == ["One two", "Three four", "Five"]               # the video: timed ones only
    left = hand.replace("[check:2 moved,3 unheard]", "[check:2 moved,3 unheard]\n[out:2]")      # left out in the editor
    assert [l.text for l in parse_lrc(left)] == ["One two", "Five"] and round(parse_lrc(left)[0].t1, 2) == 7.7, parse_lrc(left)   # it clears as before a long gap
    assert [l["out"] for l in editor_lines(left)] == [False, True, False, False] and editor_lines(left)[1]["t0"] == 8.0
    assert [round(l["t0"], 2) for l in editor_lines(src)] == [9.5, 13.5, 17.5, 29.5, 39.5]     # as parse_lrc
    # word times as other programs write them read as the usual form does
    for form in ("[00:12.00]<00:12.00>Every <00:12.50>signal <00:13.20>calls <00:14.00>",
                 "[00:12.00] <00:12.00> Every <00:12.50> signal <00:13.20> calls <00:14.00>",          # spaced out
                 "[00:12.00]Every<00:12.50> signal<00:13.20> calls<00:14.00>",                          # a time after each word
                 "[00:12.00]<00:12.00>Ev<00:12.25>ery <00:12.50>sig<00:12.80>nal <00:13.20>calls <00:14.00>",   # syllables
                 "[00:12.00]Every [00:12.50]signal [00:13.20]calls [00:14.00]"):                         # [ ], the first word without
        l = parse_lrc(form + "\n[00:20.00]Next", 30.0)[0]
        assert (l.text, l.timed_words, [round(w, 2) for w in l.words], l.end) == ("Every signal calls", True, [12.0, 12.5, 13.2], 14.0), (form, l)
        assert editor_lines(form)[0]["words"] == [12.0, 12.5, 13.2] and editor_lines(form)[0]["end"] == 14.0, form
    for form in ("[00:12.00]Every signal <00:13.20>calls", "[00:12.00]<00:12.50>Every <00:12.00>signal", "[00:12.00]Every signal"):
        assert not parse_lrc(form)[0].timed_words and editor_lines(form)[0]["words"] == [], form   # a word untimed, going back, none
    # karaoke's fill: a wrapped line's second row waits for the first; a held last word fills until the line is sung
    pic = _Pic(None, 100, 100, 0.0, [(0.1, 0.4), (0.5, 0.9), (0.2, 0.7)], 0.1, 0.5, 10, 0.5, 2)
    lyr = Lyric(10.0, 20.0, "One two three", [10.0, 11.0, 12.0], True, 16.0)
    f = lambda t: Track._fill(None, lyr, pic, t)
    assert f(10.5)[1] == 0.0 and 0.1 < f(10.5)[0] < 0.4 and f(12.5)[0] == 1.0 and 0.2 < f(12.5)[1] < 0.7, (f(10.5), f(12.5))
    assert 0.2 < f(15.0)[1] < 0.7 and f(16.5) == (1.0, 1.0), (f(15.0), f(16.5))
    print("lyrics OK")
