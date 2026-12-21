"""Compare how the two engines set text: letters, kerning, rows, title cards and the pictures of lyrics lines.

Uses the fonts that come with Windows. Needs no graphics card. --keep DIR saves each title card and lyrics picture as a
pair, Python's first.
"""
import argparse
import json
import subprocess
import sys
import tempfile
import time
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path
from types import SimpleNamespace

import numpy as np
from PIL import Image, ImageDraw, ImageFont

REPO = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(REPO))
from stviz import lyrics, overlay, text  # noqa: E402

EXE = REPO / "engine/target/debug/examples/text.exe"
FONTS = Path(r"C:\Windows\Fonts")
LATIN = [chr(c) for c in range(33, 127)] + list("éàüñçøßÆŁőžÅÉ’“”–—…¿¡€")
OTHERS = {"segoeui.ttf": "ΩЖдя©ğאבשاسلم", "YuGothM.ttc": "夢光愛あいうカタナ。、「」", "msyh.ttc": "你们说话这为爱", "malgun.ttf": "사랑해요빛나는",
          "Nirmala.ttc": "नमस्तेप्यार", "leelawui.ttf": "สวัสดีรักเธอ", "seguisym.ttf": "♪♫★☆♥✓→", "seguiemj.ttf": "😀❤🔥🎵"}
SIZES = (8, 14, 19, 27, 36, 42, 54, 72, 77, 108, 117, 216)
# The hinting of the two font libraries differs by 1/64 pixel now and then, which moves an edge by a few levels of 255. So
# this is the share of the pixels either engine inks that may differ, and by how much at most.
CHANGED, WORST = 0.002, 10
LRC = """[00:01.00]Take me to your light
[00:05.00]Don't "you" ever look away
[00:09.00]And every signal that we ever sent is falling back to where the silence always used to be, and still we send
[00:13.00]Déjà vu … 夢の中で, 사랑해 ♪
[00:17.00]AVAVA To Ty We LT, Wavy yo-yo (oh)
[00:21.00]Unbreakableunbreakableunbreakableunbreakableunbreakableunbreakable
"""


class Tally:
    def __init__(self):
        self.pictures = self.same = self.inked = self.differ = self.worst = 0

    def add(self, want: np.ndarray, got: np.ndarray) -> None:
        gap = np.abs(want.astype(np.int16) - got)
        self.pictures += 1
        self.same += not gap.any()
        self.inked += int(((want > 0) | (got > 0)).sum())
        self.differ += int((gap > 0).sum())
        self.worst = max(self.worst, int(gap.max()))

    def __str__(self):
        return f"{self.same:4} of {self.pictures:4} identical, {100 * self.differ / self.inked:.4f} % of the inked pixels differ, at most by {self.worst}"


def ask(todo: list[dict]) -> list:
    run = subprocess.run([EXE], input="".join(json.dumps(t) + "\n" for t in todo), capture_output=True, text=True, encoding="utf-8")
    assert run.returncode == 0, run.stderr
    return [json.loads(line) for line in run.stdout.splitlines()]


def letters(tmp: Path, name: str, weight: str) -> tuple[str, Tally]:
    """Every letter at every size, and a few words, whose letters meet, at a pen between two pixels."""
    path, tally = FONTS / name, Tally()
    alone, words = [*OTHERS.get(name, LATIN), " "], ["AVAVA To Ty We LT", "Night Drive (feat. Someone Else) – Part VII", "ffjÅ_"]
    todo = [dict(ask="draw", font=str(path), size=size, weight=weight, texts=texts, x=size * 1.5 + (k % 4) / 4 + 0.1, ink=255 if k % 2 else 178,
                 canvas=(size * wide, size * 3), out=str(tmp / f"{name}{weight}{size}{wide}"))
            for k, size in enumerate(SIZES) for texts, wide in ((alone, 4), *([] if name in OTHERS else [(words, 24)]))]
    for t, got in zip(todo, ask(todo), strict=True):
        font = ImageFont.truetype(str(path), t["size"])
        if weight:
            font.set_variation_by_name(weight)
        assert (got["ascent"], got["descent"]) == font.getmetrics(), (name, weight, t["size"], got["ascent"], got["descent"], font.getmetrics())
        for k, s in enumerate(t["texts"]):
            mine, want = (got["lengths"][k], got["bottoms"][k]), (font.getlength(s), font.getbbox(s)[3])
            assert mine == want, (name, weight, t["size"], s, mine, want)
        w, h = t["canvas"]
        for s, px in zip(t["texts"], np.fromfile(t["out"], np.uint8).reshape(-1, h, w), strict=True):
            img = Image.new("L", (w, h), 0)
            ImageDraw.Draw(img).text((t["x"], t["size"] * 3 // 2 - font.getmetrics()[0]), s, fill=t["ink"], font=font)
            tally.add(np.asarray(img), px)
    return f"{name} {weight}".strip(), tally


def near(a, b) -> bool:
    return np.allclose(np.asarray(a, float), np.asarray(b, float), rtol=0, atol=1e-9)


def rows() -> str:
    """The kerning of every pair of letters, and texts of all lengths set to fit."""
    pairs, texts = 0, 0
    for name in ("bahnschrift.ttf", "arial.ttf", "georgia.ttf", "segoeui.ttf", "calibri.ttf", "times.ttf"):
        face = text.Face(str(FONTS / name))
        glyphs = [face.cmap.get(ord(c), 0) for c in [*LATIN, " "]]
        got = ask([dict(ask="kern", font=face.path, letters="".join(LATIN) + " ")])[0]
        assert got == [face.kern.get(a, b) for a in glyphs for b in glyphs], f"kerning of {name}"
        pairs += len(got)
        todo = []
        for line in [*(l.text for l in lyrics.parse_lrc(LRC)), "a", "two words", "x  y\tz "]:
            for size, widest, weight, tracking in ((54, 1500, "SemiBold", 0.0), (54, 800, "SemiBold", 0.0), (42, 640, "Regular", 0.035), (33, 640, "", 0.1)):
                todo.append(dict(ask="fit", font=face.path, text=line, size=size, widest=widest, weight=weight, tracking=tracking))
        for t, got in zip(todo, ask(todo), strict=True):
            want = text.fit(face, t["text"], t["size"], t["widest"], t["weight"], t["tracking"])
            assert len(got) == len(want), t
            for g, w in zip(got, want):
                assert (g["size"], g["ascent"], g["descent"]) == (w.size, w.ascent, w.descent), t
                assert near(g["width"], w.width) and near(g["words"], [x[2:] for x in w.words]), t
                assert near(g["letters"], [(l.x, l.advance, text.FALLBACKS.index(l.font) if l.font != face.path else -1) for l in w.glyphs]), t
            texts += 1
    return f"{pairs} pairs of letters and {texts} texts set to fit: the same"


def pair(keep: Path | None, name: str, want: np.ndarray, got: np.ndarray) -> None:
    if keep:
        shown = [np.dstack([p[..., :3], np.full(p.shape[:2], 255, np.uint8)]) for p in (want, got)]
        Image.fromarray(np.concatenate(shown, 0)).save(keep / f"{name}.png")


def cards(tmp: Path, keep: Path | None) -> tuple[str, Tally]:
    tally = Tally()
    todo = [dict(ask="card", size=size, title=title, artist=artist, font=font, out=str(tmp / f"card{k}")) for k, (size, title, artist, font) in enumerate([
        ((1920, 1080), "Night Drive", "Some Artist", ""),
        ((1920, 1080), 'Déjà Vu "Again" (feat. Someone)', "Ärtist & Friends", ""),
        ((1280, 720), "A title so long that it has to be set smaller to stay clear of the middle of the frame", "Some Artist", ""),
        ((2560, 1440), "To Wavy AV", "Some Artist", ""),
        ((320, 180), "Night Drive", "Some Artist", ""),
        ((640, 360), "Jagged", "", ""),
        ((1920, 1080), "Night Drive To Avalon, Taking the Long Way Round, Vol. IV", "Some Artist", str(FONTS / "arial.ttf")),
        ((1920, 1080), "jolly", "Some Artist", str(FONTS / "georgiai.ttf")),
        ((1920, 1080), "Night Drive", "Some Artist", r"C:\no such font.ttf")])]
    ask(todo)
    for k, t in enumerate(todo):
        w, h = t["size"]
        want = np.asarray(overlay.title_card(w, h, t["title"], t["artist"], t["font"]))
        got = np.fromfile(t["out"], np.uint8).reshape(h, w, 4)
        pair(keep, f"card {k}", want, got)
        tally.add(want, got)
    return "title cards", tally


class Seen:
    """Stands in for the graphics card and keeps what it is given."""

    def texture(self, size, components, data):
        self.px = np.frombuffer(data, np.uint8).reshape(size[1], size[0], components)
        return SimpleNamespace(build_mipmaps=lambda: None)


def lines(tmp: Path, keep: Path | None, style: str) -> tuple[str, Tally]:
    tally, role = Tally(), {"rise": "rise", "cinema": "cinema"}.get(style, "big")
    todo = [dict(ask="lines", size=size, lrc=LRC, style=style, font=font, out=str(tmp / f"{style}{k}")) for k, (size, font) in enumerate([
        ((1920, 1080), ""), ((1280, 720), ""), ((320, 180), ""), ((1280, 720), str(FONTS / "georgia.ttf"))])]
    for t, got in zip(todo, ask(todo), strict=True):
        card = Seen()
        track = lyrics.Track(SimpleNamespace(w=t["size"][0], h=t["size"][1], ctx=card), lyrics.parse_lrc(LRC), style, np.full((5, 3), 0.5), t["font"])
        px = np.fromfile(t["out"], np.uint8)
        two = 0
        for i, g in enumerate(got):
            p = track.pic(i, role)
            for k in ("w", "h", "ink_w", "words", "left", "base", "size", "split", "n0"):
                assert near(g[k], getattr(p, k)), (style, t["size"], i, k, g[k], getattr(p, k))
            two += p.split > 0
            mine, px = px[:card.px.size].reshape(card.px.shape), px[card.px.size:]
            pair(keep, f"{style} {t['size'][1]} {Path(t['font']).stem} {i}", card.px, mine)
            tally.add(card.px, mine)
        assert not len(px) and 0 < two < len(got), "one row and two"
    return f"{style} lines", tally


def main() -> None:
    args = argparse.ArgumentParser(description=__doc__)
    args.add_argument("--keep", type=Path)
    args = args.parse_args()
    assert EXE.is_file(), f"Build the example first: {EXE}"
    if args.keep:
        args.keep.mkdir(parents=True, exist_ok=True)
    started, bad = time.perf_counter(), []
    with tempfile.TemporaryDirectory() as td, ProcessPoolExecutor(6) as pool:
        tmp = Path(td).resolve()
        latin = [("bahnschrift.ttf", ""), ("bahnschrift.ttf", "SemiBold"), ("bahnschrift.ttf", "Regular"), ("arial.ttf", ""), ("georgia.ttf", ""),
                 ("consola.ttf", ""), ("times.ttf", "")]
        same = pool.submit(rows)
        jobs = [pool.submit(letters, tmp, *f) for f in latin + [(n, "") for n in OTHERS]]
        jobs += [pool.submit(cards, tmp, args.keep), *(pool.submit(lines, tmp, args.keep, s) for s in lyrics.STYLES)]
        for name, t in (job.result() for job in jobs):
            print(f"{name:26} {t}")
            if t.differ > CHANGED * t.inked or t.worst > WORST:
                bad.append(name)
        print(same.result())
    print(f"{time.perf_counter() - started:.0f} s")
    assert not bad, f"too far apart: {', '.join(bad)}"
    print("TEXT PARITY PASSED")


if __name__ == "__main__":
    main()
