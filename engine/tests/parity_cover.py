"""Compare the pictures each engine makes of a song's cover: the one behind a look and the one in its disc."""
import json
import subprocess
import sys
import tempfile
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw

REPO = Path(__file__).resolve().parents[2]
DRIVER = REPO / "engine" / "target" / "debug" / "examples" / "dress.exe"
sys.path.insert(0, str(REPO))
from stviz import cover  # noqa: E402

EMBLEM = {"disc_art": "emblem", "disc_light": True}
METER = {"disc_art": "emblem", "disc_meter": True}
WORLD = {"cover": "world"}
DISC = {}
HAND = {"hue": 40.0, "vivid": 1.3}
PICKED = {"stops": ["#05061a", "#1b2f8f", "#19c8ff", "#8a4dff", "#ffe14d"]}


def synthetic_cover() -> Image.Image:
    """A wide cover with soft gradients, hard edges, small lettering-like detail and noise."""
    w, h = 640, 560
    x, y = np.meshgrid(np.linspace(0, 1, w), np.linspace(0, 1, h))
    rgb = np.stack([30 + 200 * x, 40 + 150 * (1 - np.abs(y - 0.4)), 210 * (1 - x) + 30 * y], -1)
    rgb += np.random.default_rng(4).normal(0, 6, rgb.shape)
    img = Image.fromarray(np.clip(rgb, 0, 255).astype(np.uint8))
    d = ImageDraw.Draw(img)
    d.ellipse((180, 120, 470, 410), fill=(235, 60, 40), outline=(255, 250, 240), width=5)
    for i in range(12):
        d.line((40 + 46 * i, 470, 60 + 46 * i, 530), fill=(8, 8, 12), width=1 + i % 4)
    return img


def barred_badge() -> Image.Image:
    """A badge of one's own with rows of printed bars above and below its middle."""
    img = Image.new("RGB", (768, 768), (6, 8, 20))
    d = ImageDraw.Draw(img)
    for top in (174, 453):
        for y in range(top, top + 144, 12):
            d.rectangle((180, y, 380, y + 6), fill=(30, 220, 230))
            d.rectangle((388, y, 590, y + 6), fill=(210, 100, 240))
    d.ellipse((20, 20, 748, 748), outline=(120, 140, 255), width=9)
    return img


def cases(badge: str) -> list[dict]:
    def case(name, meta, palette, look=None, tuning=None, px=300):
        return dict(name=name, meta=meta, palette=palette, look=look or {}, tuning=tuning, px=px)

    both, cover_only, neither = {"cover_recolor": True}, {"badge_recolor": False, "cover_recolor": True}, {"badge_recolor": False}
    return [
        case("Default look, cover colors", EMBLEM, "cover"),
        case("Default look, WaveForm's colors", EMBLEM, "emblem"),
        case("Default look, named palette", EMBLEM, "ember", px=411),
        case("Default look, badge as it is", EMBLEM, "cover", neither),
        case("Default look, own colors", METER, "emblem", tuning=HAND),
        case("Default look, own colors, badge as it is", METER, "ember", neither, HAND),
        case("Default look, cover in the disc", EMBLEM, "ember", both, {"badge": "cover"}),
        case("Default look, half of the cover shown", METER, "cover", tuning={"fit": 0.5}),
        case("Default look, whole cover shown", METER, "cover", tuning={"fit": 1.0}),
        case("Default look, equalizer plays", METER, "cover", {"badge": badge}, {"equalizer": True}),
        case("Default look, equalizer off", EMBLEM, "gold", {"badge": badge}),
        case("Default look, no bars to play", EMBLEM, "cover", tuning={"equalizer": True}),
        case("World", WORLD, "ember"),
        case("World, cover in its own colors", WORLD, "cover", both, px=411),
        case("World, cover in WaveForm's colors", DISC, "emblem", cover_only),
        case("World, cover in picked colors", DISC, "cover", both, PICKED),
        case("World that paints a badge", WORLD, "ember", tuning={"badge": "waveform"}),
        case("World with a badge in its disc", DISC, "gold", both, {"badge": badge}),
        case("World with a badge as it is", DISC, "gold", neither, {"badge": badge}),
    ]


def compare(name: str, part: str, want: np.ndarray, got: np.ndarray) -> tuple[int, float]:
    delta = np.abs(want.astype(np.int16) - got.astype(np.int16))
    off = float(np.count_nonzero(delta)) / delta.size
    # BLAS and Rust sum the color matrices in a different order, so a value on a rounding edge may land one step away.
    assert delta.max() <= 1 and off < 1e-4, f"{name}: the {part} differs by up to {delta.max()} in {off:.4%} of its values"
    return int(delta.max()), off


def run(work: Path, art: Image.Image, group: list[dict]) -> list[str]:
    lines = []
    work.mkdir()
    driver = subprocess.Popen([str(DRIVER), str(REPO), str(work.parent / "cover.png")], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, encoding="utf-8")
    try:
        for c in group:
            began = time.perf_counter()
            own = cover.tuning(c["tuning"])
            name, colors = cover.look_colors(art, c["palette"], own)
            shown = colors if cover.recolored(own) or name in ("cover", "emblem") else None      # as pipeline.render
            files = {"behind": str(work / "behind.raw"), "disc": str(work / "disc.raw")}
            driver.stdin.write(json.dumps({"meta": c["meta"], "px": c["px"], "config": {"look": c["look"]}, "tuning": c["tuning"],
                                           "palette": name, "colors": shown, **files}) + "\n")
            driver.stdin.flush()
            reply = json.loads(driver.stdout.readline())
            took = time.perf_counter() - began
            behind, disc = cover.dress(art, c["meta"], name, c["px"], shown, c["look"].get("badge", ""), tuned=cover.recolored(own),
                                       disc=(own or {}).get("badge"), equalizer=bool((own or {}).get("equalizer")), fit=cover.framing(own)[0],
                                       badge_recolor=c["look"].get("badge_recolor", True), cover_recolor=c["look"].get("cover_recolor", False))
            assert reply["size"] == list(behind.size), (c["name"], reply["size"], behind.size)
            assert reply["badge_light"] == disc.info.get("badge_light", 0), (c["name"], reply["badge_light"], disc.info)
            inks = disc.info.get("meter_colors")
            assert (inks is None) == (reply["meter_colors"] is None), c["name"]
            if inks is not None:
                np.testing.assert_allclose(reply["meter_colors"], inks, atol=1 / 255 + 1e-9, rtol=0)
            off = [compare(c["name"], part, np.asarray(want), np.fromfile(files[part], np.uint8).reshape(np.asarray(want).shape))
                   for part, want in (("behind", behind), ("disc", disc))]
            lines.append(f"{c['name']}: behind {off[0][1]:.5%}, disc {off[1][1]:.5%} of values one step off, light {reply['badge_light']}, {took:.1f} s")
    finally:
        driver.stdin.close()
        driver.wait(timeout=30)
    assert driver.returncode == 0
    return lines


def main() -> None:
    assert DRIVER.is_file(), f"Build the example first: {DRIVER}"
    with tempfile.TemporaryDirectory(prefix="wf-parity-cover-") as tmp:
        base = Path(tmp)
        art, badge = synthetic_cover(), base / "badge.png"
        art.save(base / "cover.png")
        barred_badge().save(badge)
        assert cover.has_equalizer(str(badge)) and not cover.has_equalizer("")
        todo = cases(str(badge))
        workers = 4
        with ThreadPoolExecutor(workers) as pool:
            for lines in pool.map(lambda i: run(base / str(i), art, todo[i::workers]), range(workers)):
                print("\n".join(lines))
    print(f"COVER PARITY PASSED ({len(todo)} looks)")


if __name__ == "__main__":
    main()
