r"""Acceptance tests. Run from the project root:

    .\.venv\Scripts\python.exe tests\acceptance.py

Plain asserts, no framework, no user files: everything runs on a synthetic song.
Sections 1-2 cover the finished core and pass today. Sections 3-7 cover the modules still to
be written (PLAN.md section 6); a module that does not exist yet is reported as TODO.
"""
import importlib
import json
import os
import random
import subprocess
import sys
import tempfile
import tomllib
import traceback
import wave
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT))
from stviz import analyze as A  # noqa: E402
from stviz import gl  # noqa: E402


def cfg() -> dict:
    """config.toml with a tiny, fast quality preset selected."""
    c = tomllib.loads((ROOT / "config.toml").read_text(encoding="utf-8"))
    c["quality"]["test"] = dict(width=320, height=180, fps=30, samples=1)
    c["video"]["quality"] = "test"
    return c


def _wav(path: Path, pcm: np.ndarray) -> None:
    with wave.open(str(path), "wb") as w:
        w.setnchannels(2)
        w.setsampwidth(2)
        w.setframerate(A.SR)
        w.writeframes((np.clip(pcm, -1, 1) * 32767).astype("<i2").tobytes())


def _probe(path: Path, stream: str, entries: str) -> dict:
    r = subprocess.run(["ffprobe", "-v", "error", "-select_streams", stream, "-show_entries", f"stream={entries}",
                        "-of", "json", str(path)], capture_output=True, text=True, check=True)
    return json.loads(r.stdout)["streams"][0]


# ------------------------------------------------------------------------------- 2. scenes

def _vis(eng, sc, f, i, pal):
    """The world's alpha (disc visibility) for frame i, [h, w] float, bottom row first."""
    eng.frame(f, i, sc, pal=pal, seed=0.5)
    return np.frombuffer(sc.tex[sc.cur - 1].read(), np.float16).reshape(eng.h, eng.w, 4)[..., 3].astype(np.float32)


def test_scenes():
    man, pals = gl.manifest(), gl.palettes()
    problems = gl.check_scenes()
    assert not problems, "\n".join(problems)
    mains = [k for k, m in man.items() if "main" in m["roles"]]
    circles = [k for k, m in man.items() if "circle" in m["roles"]]
    assert len(mains) >= 12 and len(circles) >= 6 and "circle_none" in circles, \
        f"expected 12+ scenes and 6 ring styles with none: {mains}, {circles}"
    f = A.analyze_pcm(A.synth_song(), 30)
    eng = gl.Engine(320, 180, samples=1)
    i = 21 * 30                                        # one second into the synthetic drop
    yy, xx = (np.mgrid[0:180, 0:320] + 0.5 - np.array([90, 160])[:, None, None]) / 90.0     # p units, y up
    redness = lambda px: float((px[..., 0].astype(int) - px[..., 1:].max(-1)).clip(0).mean())
    own, bare = [], {}                                 # worlds that carry the cover themselves; their frame without a cover
    for sid, meta in man.items():
        for key in ("title", "family", "roles", "energy", "demo_palette"):
            assert key in meta, f"{sid}: meta lacks '{key}'"
        assert meta["demo_palette"] in pals, f"{sid}: unknown demo_palette"
        (x0, y0, r0), rings, fx = gl.disc_spec(meta)      # raises on a bad disc / rings / ring_fx
        assert abs(x0) < 1.7 and abs(y0) < 0.9 and 0.08 < r0 < 0.6, f"{sid}: disc {meta.get('disc')} is off the frame"
        sc = eng.load(sid)                             # raises with the GLSL error if it does not compile
        for j in range(i - 30, i):                     # some history for feedback scenes
            eng.frame(f, j, sc, pal=pals["static"], seed=0.5)
        px = np.frombuffer(eng.frame(f, i, sc, pal=pals["static"], seed=0.5), np.uint8)
        assert px.size == 320 * 180 * 3, sid
        assert 1.0 < px.mean() < 200.0, f"{sid}: frame is black or blown out (mean {px.mean():.1f})"
        if {"main", "pick", "test", "optin"} & set(meta["roles"]) and not sc.feedback:
            # alpha is disc visibility: in 0..1 everywhere
            vis = _vis(eng, sc, f, i, pals["static"])[::-1]
            assert vis.min() > -0.01 and vis.max() < 1.01, f"{sid}: alpha must be 0..1, is {vis.min():.2f}..{vis.max():.2f}"
            if meta.get("cover") == "world":
                # the world carries the cover in its own picture: no disc, no ring, no sprite, anywhere
                assert vis.max() < 0.01, f"{sid}: a \"cover\": \"world\" scene must return alpha 0 everywhere (max {vis.max():.2f})"
                assert rings == ["none"], f"{sid}: a \"cover\": \"world\" scene takes no ring, not {rings}"
                own.append(sid)
                bare[sid] = redness(px.reshape(180, 320, 3))
            else:                                      # at least 88 % of the cover shows
                disc = np.hypot(xx - x0, -yy - y0) < r0
                assert vis[disc].mean() >= 0.88, f"{sid}: only {100 * vis[disc].mean():.0f} % of the cover is visible"

    from PIL import Image
    C = importlib.import_module("stviz.cover")
    red = Image.new("RGB", (64, 64), (255, 0, 0))

    # a world that carries the cover itself really shows it: a pure red cover reddens its frame
    assert own, "expected at least one scene with \"cover\": \"world\""
    eng.set_art(C.square(red))
    for sid in own:
        sc = eng.load(sid)
        for j in range(i - 30, i + 1):
            px = np.frombuffer(eng.frame(f, j, sc, pal=pals["static"], seed=0.5), np.uint8)
        got = redness(px.reshape(180, 320, 3))
        assert got > bare[sid] + 1.0, f"{sid}: the cover does not show in the world (redness {bare[sid]:.1f} -> {got:.1f})"

    # the ring layer hides the world inside its disc (where the cover goes) and adds light around it
    bg, ring = eng.load("eclipse"), eng.load("circle_bars")
    (x0, y0, r0), _, _ = gl.disc_spec(man["eclipse"])
    cy, cx = int(90 - y0 * 90), int(160 + x0 * 90)
    plain = np.frombuffer(eng.frame(f, i, bg, pal=pals["static"], seed=0.5), np.uint8).reshape(180, 320, 3)
    both = np.frombuffer(eng.frame(f, i, bg, pal=pals["static"], seed=0.5, circle=ring), np.uint8).reshape(180, 320, 3)
    assert both[cy - 2:cy + 2, cx - 2:cx + 2].max() < 40 and plain.mean() > 1.0, "the disc must be dark until the cover is laid in"
    assert np.abs(both.astype(int) - plain).mean() > 2.0, "the ring layer changed nothing"

    # the disc contract on _disctest: disc [0.5, 0.2, 0.2], a band (x 0.52..0.62, above y -0.12)
    # with visibility 0, a mirrored disc_art below. A pure red cover must sit at the disc, follow
    # the pulse, vanish behind the band and show (mirrored) in the reflection.
    eng.close()
    eng = gl.Engine(640, 360, samples=1)
    t, ring = eng.load("_disctest"), eng.load("circle_bars")
    eng.set_art(C.square(red))
    eng.set_cover(C.sprite(red, gl.cover_px(360, t)))
    px = np.frombuffer(eng.frame(f, i, t, pal=pals["static"], seed=0.5, circle=ring), np.uint8).reshape(360, 640, 3).astype(int)
    at = lambda x, y: px[int(180 - y * 180), int(320 + x * 180)]          # p units -> pixel (top row first)
    is_red = lambda c: c[0] > 150 and c[1] < 90 and c[2] < 90
    assert is_red(at(0.40, 0.20)) and is_red(at(0.45, 0.30)), f"the cover must sit at the disc: {at(0.40, 0.20)}"
    assert not is_red(at(0.0, 0.0)) and not is_red(at(0.5, 0.48)), "the cover must not spill past its disc"
    assert not is_red(at(0.57, 0.20)), f"visibility 0 must hide the cover: {at(0.57, 0.20)}"
    hid = px[int(180 - 0.45 * 180), int(320 + 0.57 * 180)]
    assert hid.sum() < 380, f"visibility 0 must hide the ring layer: {hid}"     # the band's own blue plus the bloom of the rings beside it is 210 to 300; a ring bar there is over 500
    assert at(0.40, -0.44)[0] > at(0.40, -0.44)[1] + 20, f"disc_art must reflect the cover: {at(0.40, -0.44)}"
    u = eng.scalars(f, i)                              # the analysis' scalars as the engine uses them: its kick is built from the drum hits, "big" is how big the moment is (song size 1)
    R = gl.disc_radius(0.2, 1.0, u)
    assert R > 0.2 and abs(R - 0.2 * (1 + u["badge"])) < 1e-9, "the drop uses the badge's own pulse"
    assert abs(eng._disc["u_disc"][2] - R) < 1e-6 and eng._disc["u_disc"][:2] == (0.5, 0.2), eng._disc
    eng.close()


def test_badge_motion():
    """A quieter kick on top of sustained bass gets its own movement, including in a fast run."""
    from stviz import badge
    from types import SimpleNamespace

    for fps in (30, 60):
        # A loud, flat bass envelope and a lighter kick close behind a strong one.
        f = SimpleNamespace(fps=fps, n=fps, s={"bass": np.ones(fps, np.float32)})
        hits = np.zeros((2, 8), np.float32)
        first, second = fps // 3, fps // 3 + round(0.09 * fps)
        hits[:, 0], hits[:, 5] = [first, second], [1.0, 0.45]
        motion, _ = badge.motion(f, hits)
        assert abs(motion[first:second].max() - 0.08) < 1e-6
        assert abs(motion[second - 1] - 0.025) < 1e-6, "the first pulse must give way to the second"
        assert 0.024 < motion[second:second + 2].max() - motion[second - 1] < 0.026

        # Two known kicks, a quieter copy between beats, an unrelated transient
        # and a held note that the original low-end jump counted as a kick.
        t = np.arange(5 * A.SR) / A.SR
        x = 0.5 * np.sin(2 * np.pi * 48 * t)
        s = t[:int(0.18 * A.SR)]
        kick = np.sin(2 * np.pi * (60 * s + 115 * 0.025 * (1 - np.exp(-s / 0.025)))) * np.exp(-s / 0.049)
        for stamp, gain in [(1.0, 0.8), (1.5, 0.8), (2.23, 0.5)]:
            j = round(stamp * A.SR)
            x[j:j + len(s)] += gain * kick
        x[3 * A.SR:3 * A.SR + len(s)] += 0.6 * np.sin(2 * np.pi * 208 * s) * np.exp(-s / 0.05)
        x[4 * A.SR:] = np.sin(2 * np.pi * 62 * t[4 * A.SR:])
        song = A.analyze_pcm(np.column_stack([x, x]).astype(np.float32), fps, trim=False, find_drops=False)
        table = np.zeros((3, 8), np.float32)
        table[:, 0], table[:, 5] = [fps, round(1.5 * fps), 4 * fps], [0.8, 0.8, 0.9]
        original = table.copy()
        _, weights = badge.motion(song, table)
        assert np.array_equal(table, original), "no additional camera, lighting or ring events"
        found = np.flatnonzero(weights > 0.20) / fps
        assert len(found) == 3 and np.allclose(found, [1.0, 1.5, 2.23], atol=1 / fps), found
        assert np.count_nonzero(badge.kick_weights(song, table[:1])) == 1, "one reference alone is insufficient"

    quiet = dict(bass=0.7, kick=0.9, zoom=0.4, loud_part=0.0, big=0.2, badge=0.08)
    assert np.isclose(gl.disc_radius(1.0, 1.0, quiet), 1 + (0.045 * 0.7 + 0.035 * 0.4) * 0.4)
    assert gl.disc_radius(1.0, 0.0, quiet) == 1.0


# -------------------------------------------------------------------------------- 3. looks

def test_looks():
    L = importlib.import_module("stviz.looks")
    c, man, pals = cfg(), gl.manifest(), gl.palettes()
    c["look"]["palette_source"] = "random"             # the palette bag; "cover" is checked at the end
    c["look"]["drop_scene_chance"] = 0.7               # the pairing rules; 0 (no pairs) is checked at the end
    mains = [k for k, m in man.items() if "main" in m["roles"]]

    state, rng = {}, random.Random(1)
    looks = [L.choose("Some Song", True, c, state, rng) for _ in range(len(mains))]
    assert sorted(l.main for l in looks) == sorted(mains), "shuffle bag: every main scene exactly once per cycle"
    for l in looks:
        assert l.circle in ["circle_" + r for r in gl.disc_spec(man[l.main])[1]], f"{l.main}: ring {l.circle} not in its rings list"
    n = min(len(mains), len(pals))
    assert len({l.palette for l in looks[:n]}) == n, "shuffle bag: no palette repeats within a cycle"
    assert any(l.drop for l in looks), "no look got a drop scene"
    for l in looks:
        assert 0.0 <= l.seed <= 1.0 and l.palette in pals
        if l.drop:
            a, b = man[l.main], man[l.drop]
            assert "drop" in b["roles"] and l.drop != l.main, (l.main, l.drop)
            assert b["energy"] >= a["energy"] and b["family"] != a["family"], (l.main, l.drop)

    assert all(L.choose("x", False, c, {}, random.Random(i)).drop is None for i in range(20)), "no drops, no drop scene"
    assert L.choose("Sea of Glass", True, c, {}, random.Random(7)) == L.choose("Sea of Glass", True, c, {}, random.Random(7))

    # title pairing is opt-in: off, a title word changes nothing; on, it decides (word starts only)
    word, scene = next((w, k) for k in mains for w in man[k].get("affinity", [])
                       if sum(L._matches(man[j], w) for j in mains) == 1)
    assert not c["look"]["title_pairing"], "title_pairing must default to false in config.toml"
    for mood in (None, (0.5, 0.5)):
        assert all(L.choose(word.title(), True, c, {}, random.Random(i), mood=mood).main
                   == L.choose("Zzz", True, c, {}, random.Random(i), mood=mood).main for i in range(50)), \
            f"title pairing is off, yet the word '{word}' changed the pick"
    cp = cfg()
    cp["look"]["title_pairing"] = True
    for mood in (None, (0.5, 0.5), (0.0, 1.0)):
        assert all(L.choose(word.title() + " Song", True, cp, {}, random.Random(i), mood=mood).main == scene for i in range(20)), \
            f"title pairing on: '{word}' must get {scene}"
    assert L.choose("x" + word, True, cp, {}, random.Random(0), mood=(0.5, 0.5)).main == \
        L.choose("x" + word, True, c, {}, random.Random(0), mood=(0.5, 0.5)).main, "pairing must match at word starts only"
    st = {"recent": [scene]}                           # ... and only when the scene is free under the recency rule
    assert L.choose(word.title(), True, cp, st, random.Random(0), mood=(0.5, 0.5)).main != scene, "recency must win"

    # pins: a pinned song always gets its scene, with a ring from that scene's list
    pinned = cfg()
    assert pinned["look"]["pin"].get("Aurora Pulse") == "cubes", "config.toml [look.pin] must pin Aurora Pulse to cubes"
    pinned["look"]["pin"] = {"Pinned Song": mains[-1]}
    for mood in (None, (0.0, 0.0), (1.0, 1.0)):
        l = L.choose("Pinned Song", True, pinned, {}, random.Random(3), mood=mood)
        assert l.main == mains[-1] and l.circle in L.ring_ids(l.main, pinned), (mood, l)

    # [look] circle = false: every song gets the ring style "none"
    nc = cfg()
    nc["look"]["circle"] = False
    assert {L.choose("x", True, nc, {}, random.Random(i), mood=(0.5, 0.5)).circle for i in range(10)} == {"circle_none"}

    # [look] rings (the app's Ring row): a world's chosen ring, whatever the song's mood; one the world does not list
    # is not used, and rings off still means none
    assert c["look"]["rings"] == {}, "config.toml [look] rings must be empty: every look picks its ring by the song"
    world = next(k for k in L.visuals(man) if len(L.ring_ids(k, c)) > 1)
    style = L.ring_ids(world, c)[-1].removeprefix("circle_")
    cr = cfg()
    cr["look"]["rings"] = {world: style}
    for mood in (None, (0.05, 0.3), (0.95, 0.9)):
        assert all(L.choose("x", True, cr, {}, random.Random(i), mood=mood, want=world).circle == "circle_" + style
                   for i in range(5)), (world, style, mood)
    cr["look"]["rings"] = {world: "gone"}
    assert L.choose("x", True, cr, {}, random.Random(0), want=world).circle in L.ring_ids(world, cr), "a ring it does not list"
    cr["look"]["circle"], cr["look"]["rings"] = False, {world: style}
    assert L.choose("x", True, cr, {}, random.Random(0), want=world).circle == "circle_none", "rings off: none"

    # keep-look: scene and seed stay; a retired scene or a ring the world no longer lists is picked again
    old = L.Look("nebula", None, "cover", 0.1234, "circle_bars", [0.4, 0.4])
    k = L.keep(old, "x", True, c, {}, random.Random(0), old.mood)
    assert (k.main, k.seed) == ("nebula", 0.1234) and k.circle in L.ring_ids("nebula", c), k
    k = L.keep(L.Look("nebula", None, "cover", 0.1, "circle_gone"), "x", True, c, {}, random.Random(0), (0.4, 0.4))
    assert k.main == "nebula" and k.circle in L.ring_ids("nebula", c), "a ring the world does not list is picked again"
    k = L.keep(L.Look("_halo", None, "cover", 0.1, "circle_bars"), "x", True, c, {}, random.Random(0), (0.4, 0.4))
    assert k.main in mains and k.circle in L.ring_ids(k.main, c), "a retired scene is picked again"
    k = L.keep(old, "Pinned Song", True, pinned, {}, random.Random(0), old.mood)
    assert k.main == mains[-1], "a pin wins over the saved scene"

    c2 = cfg()
    c2["look"]["scenes"] = ["halo", "nebula"]
    for i in range(20):
        l = L.choose("x", True, c2, {}, random.Random(i))
        assert l.main in ("halo", "nebula") and l.drop in (None, "halo", "nebula"), "scene whitelist ignored"

    with tempfile.TemporaryDirectory() as d:
        st = {}
        L.choose("x", True, c, st, random.Random(3))
        L.save_state(Path(d) / "state.json", st)
        assert L.load_state(Path(d) / "state.json") == st
        assert L.load_state(Path(d) / "missing.json") == {}

    # with a mood: calm songs get calm scenes and calm circle styles, and a batch varies
    M = importlib.import_module("stviz.mood")
    assert M.place({k: mu for k, (mu, sd) in M._REF.items()}) == (0.5, 0.5), "the catalogue middle"
    calm = L.choose("x", True, c, {}, random.Random(0), mood=(0.05, 0.3))
    loud = L.choose("x", True, c, {}, random.Random(0), mood=(0.95, 0.3))
    assert man[calm.main]["mood"][0] < 0.4 < man[loud.main]["mood"][0], (calm.main, loud.main)
    calmest = min(man[r]["energy"] for r in L.ring_ids(calm.main, c))
    assert man[calm.circle]["energy"] == calmest and calm.mood == [0.05, 0.3], (calm.circle, calm.mood)
    st = {}
    picks = [L.choose("x", True, c, st, random.Random(i), mood=(0.5, 0.5)).main for i in range(3)]
    assert len(set(picks)) == 3, f"recently used scenes must step aside: {picks}"

    c3 = cfg()
    c3["look"]["palette_source"], c3["look"]["drop_scene_chance"] = "cover", 0.0
    assert L.choose("x", True, c3, {}, random.Random(0)).palette == "cover", "palette_source cover ignored"
    assert all(L.choose("x", True, c3, {}, random.Random(i)).drop is None for i in range(20)), "chance 0: no pairs"


# ------------------------------------------------------------------------------- 4b. cover

def test_cover():
    C = importlib.import_module("stviz.cover")
    from PIL import Image
    art = Image.new("RGB", (1024, 576), (10, 20, 48))                # navy, with a big green area
    art.paste((40, 200, 140), (100, 100, 700, 450))
    square = Image.new("RGB", (1024, 1024))                         # letterboxed like the songs' covers
    square.paste(art, (0, 224))
    assert C.crop(square).size == (1024, 576), "letterbox bars must be cut off"

    im = C.sprite(Image.new("RGB", (300, 200), (200, 200, 200)), 100)
    px = np.asarray(im).astype(int)
    assert im.mode == "RGBA" and im.size == (102, 102), "diameter + one transparent pixel all round"
    assert px[51, 51, 3] == 255 and px[51, 1, 3] > 100 and px[51, 0, 3] == 0 and px[1, 1, 3] == 0, "a disc of the given diameter"
    assert (px[..., :3] <= px[..., 3:] + 1).all(), "alpha must be premultiplied"
    assert px[51, 4, 0] < px[51, 51, 0] - 30, "darker toward the rim, under glass"
    assert C.square(art).size == (576, 576), "the centre square"

    def lab(hexes):
        return C.oklab(gl.hex_to_linear(hexes))
    pal = lab(C.palette(art))
    hue = np.degrees(np.arctan2(pal[:, 2], pal[:, 1])) % 360
    g = lab(["#28c88c"])[0]
    want = np.degrees(np.arctan2(g[2], g[1])) % 360
    assert len(pal) == 5 and (np.diff(pal[:, 0]) > 0).all(), "stops must go dark to light"
    assert abs((hue[2] - want + 180) % 360 - 180) < 20, f"primary should be the cover's green, hue {hue[2]:.0f} vs {want:.0f}"
    grey = lab(C.palette(Image.new("RGB", (64, 64), (128, 128, 128))))
    assert np.hypot(grey[:, 1], grey[:, 2]).max() < 0.02, "a grey cover gives a grey palette"


# --------------------------------------------------------------------------- 4. title card

def test_overlay():
    O = importlib.import_module("stviz.overlay")
    for w, h in ((1280, 720), (2560, 1440)):
        im = O.title_card(w, h, "Unseen (Halloween Edition)", "StaticTrapeze")
        assert im.mode == "RGBA" and im.size == (w, h)
        px = np.asarray(im).astype(int)
        a = px[..., 3]
        assert a.max() > 200, "nothing drawn"
        assert a[: int(h * 0.70)].max() == 0 and a[:, int(w * 0.70):].max() == 0, "must stay in the bottom-left block"
        assert (px[..., :3] <= a[..., None] + 1).all(), "alpha must be premultiplied"
    T = O.title_alpha
    assert T(0.5, 180, "intro") == 0 and T(5.0, 180, "intro") == 1 and T(12.0, 180, "intro") == 0
    assert 0 < T(1.6, 180, "intro") < 1 and 0 < T(8.7, 180, "intro") < 1
    assert T(100.0, 180, "always") == 1 and T(5.0, 180, "off") == 0


# ---------------------------------------------------------------------------- 5. selection

def test_selection():
    P = importlib.import_module("stviz.__main__").parse_selection     # importing must not start the menu
    assert P("3", 10) == [2]
    assert P("1,4,7-9", 10) == [0, 3, 6, 7, 8]
    assert P(" 2 , 2,1 ", 5) == [0, 1], "sorted, unique"
    assert P("a", 3) == [0, 1, 2]
    for bad in ("0", "11", "x", "3-1", "", "1,,2"):
        try:
            P(bad, 10)
        except ValueError:
            continue
        raise AssertionError(f"parse_selection({bad!r}) should raise ValueError")

    # A song is made when it has a video: its own, or only another one of it (the owner: "Not made" wanted to make
    # again a song whose only video was "Unseen (Halloween Edition) (Nebula).mp4"). Only a look's name in the brackets.
    C = importlib.import_module("stviz.config")
    with tempfile.TemporaryDirectory() as d:
        d = Path(d)
        for name in ("Own.mp4", "Again (Opal).mp4", "Again (Opal 2).mp4", "Unseen (Halloween Edition) (Nebula).mp4",
                     "Broken (Opal).part.mp4", "Other (Not A Look).mp4", "case only.mp4"):
            (d / name).write_bytes(b"")
        os.utime(d / "Again (Opal).mp4", (1e9, 1e9))
        songs = [Path(f"{t}.flac") for t in ("Own", "Again", "Unseen", "Unseen (Halloween Edition)", "Broken", "Other",
                                             "Case Only", "Never")]
        m = {s.stem: p.name for s, p in C.made(d, songs).items()}
        assert m == {"Own": "Own.mp4", "Again": "Again (Opal 2).mp4", "Unseen (Halloween Edition)": "Unseen (Halloween Edition) (Nebula).mp4",
                     "Case Only": "case only.mp4"}, m

    # A soft drop is found on its own first frame, whichever way its start (seconds, 3 decimals) was rounded: 144.867
    # is frame 8692 (144.8667 s), and its first frame went unsoftened, a full white flash (the owner: "extra flashy").
    from types import SimpleNamespace
    G = importlib.import_module("stviz.gl")
    f = SimpleNamespace(fps=60, drops=[(130.3, 143.867), (144.867, 157.817), (160.0, 170.0)], rings=[160.0])
    assert [G.soft_drop_start(f, i) for i in (7817, 7818, 8691, 8692, 9599, 9600)] == [None, 7818, 7818, 8692, 8692, None]


# ------------------------------------------------------------------ 5c. one timeline for every output

def test_beats():
    """docs/AUDIO_TIMING_PLAN.md 4: the beat (analyze.beat_map) the drop finder and the picture both ask. A steady song
    keeps its one grid; a song whose tempo moves is followed through it, without taking a half or double tempo or the
    off-beat for the beat; where no beat is clear nothing is said, and nothing is ever added on an empty beat."""
    def hits(rows):
        rows = sorted(rows)
        H = np.zeros((len(rows), 6), np.float32)
        for k, (t, s) in enumerate(rows):
            H[k] = (round(t * 60), s, 1.0, s, 0.0, 0.0)
        return H

    def beats(bpm, dur=120.0):
        out, t = [], 1.0
        while t < dur:
            out.append(t)
            t += 60.0 / bpm(t)
        return np.array(out)

    def song(kicks, extra=()):
        """Kicks on the beats (1.0), a hi-hat on each off-beat (0.65), and any extra hits; its map, kicks and hats."""
        hats = (kicks[1:] + kicks[:-1]) / 2
        H = hits([(t, 1.0) for t in kicks] + [(t, 0.65) for t in hats] + list(extra))
        return A.beat_map(H, 60), H[H[:, 1] == 1.0, 0] / 60, H[H[:, 1] == 0.65, 0] / 60

    for bpm in (100, 128, 150):
        B, k, h = song(beats(lambda t: bpm))
        assert B.pieces is None and B.grid is not None and abs(60 / B.grid[0] - bpm) < 0.05, (bpm, B.grid)
        assert B.on(k, 0.045).all() and not B.on(h, 0.045).any(), bpm
    for name, bpm, dur in (("a jump", lambda t: 120 if t < 60 else 150, 120), ("a ramp", lambda t: 120 + 20 * t / 120, 120),
                           ("a long ramp", lambda t: 100 + 60 * t / 150, 150)):
        B, k, h = song(beats(bpm, dur))
        assert B.pieces is not None, name
        assert B.on(k, 0.045).mean() >= 0.95 and B.on(h, 0.045).mean() <= 0.05, (name, B.on(k, 0.045).mean(), B.on(h, 0.045).mean())
    b = beats(lambda t: 125)
    sync = np.array([t + 1.5 * 60 / 125 for t in b[::4]])        # a kick on the "and" of 2 in every bar
    B, k, _ = song(b, [(t, 0.8) for t in sync])
    assert B.pieces is None and B.on(k, 0.045).all() and not B.on(sync, 0.045).any(), "syncopation is not the beat"
    b = beats(lambda t: 140)
    B, k, _ = song(b[(b < 50) | (b > 58)])                       # 8 s of silence: the beat carries on after it
    assert B.on(k, 0.045).all() and B.pieces is None
    rng = np.random.default_rng(1)
    t = np.cumsum(rng.exponential(0.35, 400))
    H = hits([(x, s) for x, s in zip(t[t < 120], rng.uniform(0.6, 1.2, int((t < 120).sum())))])
    B = A.beat_map(H, 60)
    assert B.offset(30.0) is None and B.on(np.array([1.0, 2.0]), 0.045).all(), "no stable beat: nothing is said"
    # One beat for every look and every frame rate; no row for an empty beat.
    h = A.listen(A.synth_song())
    f60, f30 = A.with_drops(h, fps=60), A.with_drops(h, fps=30)
    assert f60.beats is f30.beats and f60.beats.grid is not None
    assert len(gl.hit_table(A.with_drops(h, [], fps=60))) == len(f60.hits), "the beat adds no hit"


def test_returns():
    """A break of a second or more inside a drop, the music back after it, is a soft drop (analyze.returns_inside): the
    owner's returns on Unseen (Halloween Edition) follow breaks of 1.1 and 2.6 s; the dips other songs come back from
    unmarked last 0.9 s at most. A half-second dip is none."""
    t = np.arange(int(58.0 * A.SR)) / A.SR

    def song(gap):
        x = np.zeros_like(t)
        for k in np.arange(1.0, 52.0, 0.5):
            m = (t >= k) & (t < k + 0.30)
            x[m] += np.sin(2 * np.pi * 60 * (t[m] - k)) * np.exp(-(t[m] - k) / 0.04)
        x = (x + 0.3 * np.sin(2 * np.pi * 440 * t) + 0.25 * np.sin(2 * np.pi * 45 * t)) * np.where((t >= 20) & (t < 44), 1.0, 0.12)
        x[(t >= gap[0]) & (t < gap[1])] *= 0.001
        x[t >= 52] = 0.0
        return np.stack([x, x], 1).astype(np.float32)

    was = A.RETURNS_INSIDE
    try:
        long_break, dip = A.listen(song((30.75, 32.0))), A.listen(song((31.5, 32.0)))
        A.RETURNS_INSIDE = True
        ev = A.drop_part(long_break)["events"]
        assert [m for _, _, m in ev] == [True, False] and abs(ev[1][0] - 32.0) < 0.02 and ev[0][1] < ev[1][0], ev
        assert A.drop_part(long_break)["found"][1]["reason"] == "A return inside a drop: soft or none"
        assert [m for _, _, m in A.drop_part(dip)["events"]] == [True], "a half-second dip is no drop"
        A.RETURNS_INSIDE = False
        assert [m for _, _, m in A.drop_part(long_break)["events"]] == [True], "the rule is what finds it"
    finally:
        A.RETURNS_INSIDE = was


def test_lifts():
    """A sustained lift inside a drop (analyze.lifts: louder, brighter, the bass stepping back, another spectrum) is a soft
    drop: Unseen (Halloween Edition)'s returns at 1:01.7, 2:01.7 and 2:24.9. Only louder is none."""
    t = np.arange(int(58.0 * A.SR)) / A.SR

    def song(hiss, bass):
        x = np.zeros_like(t)
        for k in np.arange(1.0, 52.0, 0.5):
            m = (t >= k) & (t < k + 0.30)
            x[m] += np.sin(2 * np.pi * 60 * (t[m] - k)) * np.exp(-(t[m] - k) / 0.04)
        up = t >= 32.0
        hi = np.convolve(hiss * np.random.default_rng(0).standard_normal(len(t)) * up, [1, -1], "same")
        x = (x + 0.3 * np.sin(2 * np.pi * 440 * t) + 0.35 * np.sin(2 * np.pi * 70 * t) * np.where(up, bass, 1.0) + hi) \
            * np.where((t >= 20) & (t < 44), 1.0, 0.12) * np.where(up, 1.18, 1.0)
        x[t >= 52] = 0.0
        return np.stack([x, x], 1).astype(np.float32)

    was = A.LIFTS
    try:
        lift, louder = A.listen(song(0.05, 0.7)), A.listen(song(0.0, 1.0))
        A.LIFTS = True
        ev = A.drop_part(lift)["events"]
        assert [m for _, _, m in ev] == [True, False] and abs(ev[1][0] - 32.0) < 0.02, ev
        assert A.drop_part(lift)["found"][1]["reason"] == "A lift inside a drop: soft or none"
        assert [m for _, _, m in A.drop_part(louder)["events"]] == [True], "only louder is no drop"
        A.LIFTS = False
        assert [m for _, _, m in A.drop_part(lift)["events"]] == [True], "the rule is what finds it"
    finally:
        A.LIFTS = was


def _rings(f):
    """{frame a ring is born on: rows}, from the engine's own table, and each main drop's impact frame."""
    tab = gl.hit_table(f)
    born = {}
    for row in tab[tab[:, 2] > 0]:
        born.setdefault(int(row[0]), []).append(row)
    return tab, born, [a for a, _, main in A.events_of(f) if main]


def test_timing():
    """The drops of docs/AUDIO_TIMING_PLAN.md stage 1: one analysis for every quality, a saved time used as it is, and
    every main drop's ring born on its impact's frame (no second kick for it)."""
    c = cfg()
    assert (c["quality"]["draft"]["width"], c["quality"]["draft"]["height"], c["quality"]["draft"]["fps"]) == (1280, 720, 30)
    assert all(c["quality"][q]["fps"] == 60 for q in ("standard", "high", "4k"))
    h = A.listen(A.synth_song())                                   # kicks every 0.5 s from 1.0 s, loud 20-40 s
    auto = A.drop_part(h)
    for fps in (30, 60):
        f = A.with_drops(h, part=auto, fps=fps)
        assert f.drops == auto["drops"] and f.rings == auto["rings"], "the same drops at every quality"

    # A saved time is the drop's time: 30.05 s is frame 1803 at 60 fps, not the kick at 30.0 (a hit within 70 ms used to
    # win), and frame 902 at 30. Each main drop has exactly one ring, born on its impact's frame; a soft drop none.
    for pins, fps, want in ((["30.05"], 60, [1803]), (["30.05"], 30, [902]), (["30.02"], 60, [1801]), (["29.98"], 60, [1799]),
                            (["45.25"], 60, [2715]), (["30.0", "30.01"], 60, [1800, 1801]), (["30.0", "30.01"], 30, [900]),
                            (["30.01 soft", "30.0"], 30, [900]), (["30.0 soft", "35.0"], 60, [2100])):
        f = A.with_drops(h, pins, fps=fps)
        tab, born, mains = _rings(f)
        assert mains == want and sorted(born) == want and all(len(r) == 1 for r in born.values()), (pins, fps, mains, born)
        for a in mains:
            assert f.s["impact"][a] == 1.0, (pins, fps, a)
            _, rows, _ = gl.hits_at(tab, a, fps)
            assert rows[0, 0] == 0.0 and rows[0, 1] > 0, f"the ring starts on the impact's frame: {rows[0]}"
        # A world's "ring_hold" keeps the newest drop's row past the ring's own life (2.25 s), once; without it, gone.
        a, late = max(mains), max(mains) + 4 * fps
        assert not (gl.hits_at(tab, late, fps)[1][:, 1] > 0).any(), "the drop's row is gone after its ring's life"
        kept = gl.hits_at(tab, late, fps, hold=6.0)[1]
        assert abs(kept[0, 0] - 4.0) < 1e-6 and kept[0, 1] > 0 and not (kept[1:, 1] > 0).any(), f"ring_hold keeps it: {kept[:2]}"
        assert np.array_equal(gl.hits_at(tab, a, fps, hold=6.0)[1], gl.hits_at(tab, a, fps)[1]), "and adds nothing while the ring lives"
        hits = set(f.hits[:, 0].astype(int))
        for a, rows in born.items():
            if a not in hits:                                     # a ring of its own: light and ring only
                assert rows[0][5] == 0 and rows[0][7] == 0, f"no camera kick or wind-up for a ring alone: {rows[0]}"
        kicks = tab[tab[:, 5] > 0]
        assert len(kicks) == int((gl.hit_table(A.with_drops(h, [], fps=fps))[:, 5] > 0).sum()), "a ring adds no kick"
    # a stronger drum just before or after the mark keeps its own time and weight
    f = A.with_drops(h, ["30.02"], fps=60)
    plain = gl.hit_table(A.with_drops(h, [], fps=60))
    tab = gl.hit_table(f)
    drum = tab[tab[:, 0] == 1800][0]
    assert np.array_equal(drum, plain[plain[:, 0] == 1800][0]), (drum, plain[plain[:, 0] == 1800][0])
    assert not (gl.hit_table(A.with_drops(h, None, find_drops=False, fps=60))[:, 2] > 0).any(), "drops off: no ring"

    # A mark after the music (the last 2 s of the video) is no drop; the api refuses it (analyze.last_start).
    last = A.last_start(h)
    assert A.frame_of(last, 60) == h.n_out - 2 * 60 - 1 and A.frame_at(A.ms_of(last) + 1, 1000, 60) == h.n_out - 2 * 60
    assert A.drop_part(h, [str(last)])["events"] and not A.drop_part(h, [f"{last + 0.001:.3f}"])["events"]
    assert A.with_drops(h, ["0.001"], fps=30).events[0][0] == 0, "the very first tick takes a drop (the api takes it)"

    # Exact moments (docs/AUDIO_TIMING_REVIEW.md 2): a drop is put on a video's frame from its own count. Tick 1805 is
    # 30.0833 s, halfway between Draft's frames 902 and 903: the later one, though its millisecond (30.083) rounds down;
    # 30.083 typed by hand is a moment before the tie: 902. A numeric still is the nearest frame, not a cut-off one.
    part = {"drops": [(30.083, 40.0)], "rings": [30.083], "events": [(30.083, 40.0, True)], "exact": [(1805 * 50, 2400 * 50)]}
    assert A.with_drops(h, part=part, fps=30).events == [(903, 1200, True)] and A.with_drops(h, part=part, fps=60).events == [(1805, 2400, True)]
    assert A.with_drops(h, ["30.083"], fps=30).events[0][0] == 902 and A.with_drops(h, ["30.083"], fps=60).events[0][0] == 1805
    assert [A.frame_at(q, 1000, 30) for q in (30083, 30084)] == [902, 903]
    P = importlib.import_module("stviz.preview")
    assert P._frame_index(A.with_drops(h, [], fps=60), "20.995") == 1260 and P._frame_index(A.with_drops(h, [], fps=30), "20.995") == 630
    # every drum hit and onset on the frame its own count converts to, at every rate (a float32 count is a whole one)
    for fps in (24, 25, 30, 50, 60):
        g = A.with_drops(h, [], fps=fps)
        want = (2 * np.rint(h.hits[: len(g.hits), 0]).astype(np.int64) * fps + A.FINE) // (2 * A.FINE)
        assert np.array_equal(g.hits[:, 0].astype(np.int64), want), fps

    # Renders and pictures read one cached analysis: another quality or another list does not listen again, and a cache
    # that cannot be written costs only the analysis again.
    calls = []
    listen, cache = P.listen, P.CACHE
    P.listen = lambda *x: calls.append(1) or listen(*x)
    try:
        with tempfile.TemporaryDirectory() as d:
            song = Path(d) / "Timing Song.wav"
            _wav(song, A.synth_song()[: A.SR * 30])
            P.CACHE = Path(d) / "cache"
            a = P.analysis(str(song), 60, None, True, True)
            b = P.analysis(str(song), 30, ["21.0", "25.5 soft"], True, True)
            assert len(calls) == 1 and a.drops != b.drops and b.events[0][0] == 630, (calls, b.events)
            (Path(d) / "blocked").write_bytes(b"")
            P.CACHE = Path(d) / "blocked" / "cache"
            f = P.analysis(str(song), 30, None, True, True)
            assert len(calls) == 2 and f.n == a.n // 2 + a.n % 2 and f.drops == a.drops
    finally:
        P.listen, P.CACHE = listen, cache


def test_scorer():
    """tools/drop_score.py's checks (docs/AUDIO_TIMING_REVIEW.md 1): clean on the engine's own drops, and each one fails
    when its own fault is put in: a pin gone, an impact a frame late, a ring twice, a mark the engine refuses, Draft's
    event a frame off while its source time stays. A mark that goes missing never shrinks the count."""
    sys.path.insert(0, str(ROOT / "tools"))
    S = importlib.import_module("drop_score")
    h = A.listen(A.synth_song())                                   # kicks every 0.5 s from 1.0 s, loud 20-40 s
    marks, lo, hi = [(21.0, True), (30.5, False)], 0, h.n_out - 2 * A.RATE - 1
    assert [S.frame_oracle(q, r, fps) for q, r, fps in ((3842, 240, 60), (4991, 60, 30), (83183, 1000, 30), (64050, 1000, 60),
                                                         (64050, 1000, 30), (61733, 1000, 60))] == [961, 2496, 2495, 3843, 1922, 3704]
    for fps in (30, 60):
        f = A.with_drops(h, ["21.0", "30.5 soft"], fps=fps)
        rings, imp = S.ring_frames(f), f.s["impact"]
        ok = S.pinned_report(marks, f.events, rings, imp, fps, lo, hi)
        assert ok["clean"] and ok["marks"] == 2 and ok["expected"] == 2, ok
        gone = S.pinned_report(marks, f.events[1:], rings, imp, fps, lo, hi)
        assert not gone["clean"] and gone["marks"] == 2 and gone["missing"] == [21.0], gone
        assert S.pinned_report(marks, f.events, rings, np.roll(imp, 1), fps, lo, hi)["impact_off"] == [21.0, 30.5]
        assert S.pinned_report(marks, f.events, rings + rings[:1], imp, fps, lo, hi)["ring_duplicate"] == [21.0]
        assert S.pinned_report(marks, [(a, b, True) for a, b, _ in f.events], rings, imp, fps, lo, hi)["kind"] == [30.5]
        late = S.pinned_report(marks + [((hi + 1) / A.RATE, True)], f.events, rings, imp, fps, lo, hi)
        assert late["rejected"] and late["marks"] == 3 and not late["clean"], late
    src = S.source_drops(h)                                        # the finder's own, before anything is rounded
    assert src and all(isinstance(a, int) for a, *_ in src)
    for fps in (30, 60):
        f = A.with_drops(h, fps=fps)
        n = S.video_frames(h, fps)
        o = S.output_report(src, f.events, S.ring_frames(f), f.s["impact"], fps, n, marks)
        assert not o["projection"]["start_off"] and not o["projection"]["ring_missing"], o["projection"]
        moved = [(a + 1, b, m) if i == 0 else (a, b, m) for i, (a, b, m) in enumerate(f.events)]
        bad = S.output_report(src, moved, S.ring_frames(f), f.s["impact"], fps, n, marks)
        assert bad["projection"]["start_off"] and bad["projection"]["unexpected"], bad["projection"]
        assert o["preds"] == [(a / fps, m) for a, _, m in f.events] and len(o["found"]) == len(f.events)


def test_approval():
    """Keeping the finder's drops changes nothing in the picture (docs/AUDIO_TIMING_REVIEW.md 3): the list with the
    snapshot of their ticks draws what the finder's own analysis draws, at every rate. An edit changes only the drop
    edited and the one before it; main or soft changed keeps the moments; a time typed by hand is the owner's, even at
    the very millisecond the finder showed; a snapshot of another file, or of a drop no longer in the list, is not used."""
    sys.path.insert(0, str(ROOT / "tools"))
    S = importlib.import_module("drop_score")
    P = importlib.import_module("stviz.preview")
    h = A.listen(A.synth_song())                                   # kicks every 0.5 s from 1.0 s, loud 20-40 s
    auto = A.drop_part(h)
    entries, kept = S.editor_entries(auto["found"])
    acc = A.drop_part(h, entries, kept=kept)
    assert acc["exact"] == auto["exact"] and acc["events"] == auto["events"], (acc["exact"], auto["exact"])
    for fps in (24, 25, 30, 50, 60):
        fa, fb = A.with_drops(h, part=auto, fps=fps), A.with_drops(h, part=acc, fps=fps)
        assert fa.events == fb.events and all(np.array_equal(fa.s[k], fb.s[k]) for k in ("drop", "impact", "build")), fps
        assert np.array_equal(gl.hit_table(fa), gl.hit_table(fb)) and np.array_equal(A.drop_mix(fa), A.drop_mix(fb)), fps

    # Two drops kept as found: each on its tick (1805 is halfway between Draft's frames 902 and 903: the later one) and
    # to the end the finder gave it.
    pins, kept = ["20.0", "30.083 soft"], {20000: (1200, 1700, 1805), 30083: (1805, 2400, None)}
    part = A.drop_part(h, pins, kept=kept)
    assert part["exact"] == [(1200 * 50, 1700 * 50), (1805 * 50, 2400 * 50)], part["exact"]
    for fps in (24, 25, 30, 50, 60):
        assert A.with_drops(h, part=part, fps=fps).events == [
            (A.frame_at(1200, 60, fps), A.frame_at(1700, 60, fps), True), (A.frame_at(1805, 60, fps), A.frame_at(2400, 60, fps), False)]
    assert A.drop_part(h, ["20.0", "30.083"], kept=kept)["exact"] == part["exact"], "main or soft changed: the same moments"
    gone = A.drop_part(h, ["20.0"], kept=kept)                       # the one after it removed: its end worked out again
    assert gone["exact"] == A.drop_part(h, ["20.0"])["exact"] and gone["exact"][0][1] != 1700 * 50, gone["exact"]
    moved = A.drop_part(h, ["20.0", "31.0 soft"], kept={20000: kept[20000]})   # the second moved by hand
    assert moved["exact"] == A.drop_part(h, ["20.0", "31.0 soft"])["exact"] and moved["exact"][1][0] == 31000 * 3
    typed = A.drop_part(h, ["20.0", "30.083 soft"], kept={20000: kept[20000]})  # typed at the millisecond it showed
    assert A.with_drops(h, part=typed, fps=30).events[1][0] == 902 and A.with_drops(h, part=part, fps=30).events[1][0] == 903
    three = A.drop_part(h, ["20.0", "25.0 soft", "30.083 soft"], kept=kept)      # one placed between: the first's end again
    assert three["exact"][2] == part["exact"][1] and three["exact"][0][1] != 1700 * 50, three["exact"]

    # The snapshot as the settings keep it (preview.kept_drops): its file, its drops still in the list, each tick showing
    # as that millisecond; and through the drop cache (written, read back) the same picture.
    with tempfile.TemporaryDirectory() as d:
        song = Path(d) / "Kept Song.wav"
        _wav(song, A.synth_song()[: A.SR * 45])
        snap = {"file": P.file_id(str(song)), "rate": A.RATE, "drops": [{"t": 20.0, "tick": 1200, "end": 1700, "next": None},
                                                                          {"t": 25.0, "tick": 1499, "end": 1600, "next": None}]}
        cfg = {"found_drops": {"Kept Song": snap}}
        assert P.kept_drops(str(song), cfg, ["20.0", "25.0 soft"]) == {20000: (1200, 1700, None)}, "1499 shows as 24.983"
        assert P.kept_drops(str(song), cfg, ["21.0"]) is None and P.kept_drops(str(song), cfg, None) is None
        assert P.kept_drops(str(song), {"found_drops": {"Kept Song": {**snap, "rate": 50}}}, ["20.0"]) is None
        st = song.stat()
        os.utime(song, ns=(st.st_atime_ns, st.st_mtime_ns + 10 ** 9))   # the song replaced: its ticks are not this file's
        assert P.kept_drops(str(song), cfg, ["20.0"]) is None
        cache = P.CACHE
        try:
            P.CACHE = Path(d) / "cache"
            h2 = P.heard(str(song), True)
            auto2 = A.drop_part(h2)
            e2, k2 = S.editor_entries(auto2["found"])
            for fps in (30, 60):
                first = P.analysis(str(song), fps, e2, True, True, k2)
                again = P.analysis(str(song), fps, e2, True, True, k2)
                own = A.with_drops(h2, part=auto2, fps=fps)
                assert first.events == again.events == own.events and np.array_equal(again.s["drop"], own.s["drop"]), fps
        finally:
            P.CACHE = cache


def test_kick_weights():
    """Every decision about a drum hit is made once, from its own moment (docs/AUDIO_TIMING_REVIEW.md 4): on the beat or
    not, a kick under the bass, how heavy, a run, room for a wind-up, and the badge's softening and its quieter copies;
    a video at any rate only puts them on its frames. An unknown beat is the same policy everywhere: a hit there counts
    as on the beat, whether the song has no steady tempo at all or a stretch of a moving one has no clear beat."""
    from types import SimpleNamespace
    from stviz import badge
    h = A.listen(A.synth_song())
    rows = {fps: gl.hit_table(A.with_drops(h, [], fps=fps)) for fps in (24, 25, 30, 50, 60)}
    for fps, tab in rows.items():                                  # by source hit: the table's rows are the hits, in order
        assert len(tab) == len(rows[60]) and np.allclose(tab[:, [1, 5, 6, 7]], rows[60][:, [1, 5, 6, 7]], atol=1e-6), fps
        assert np.array_equal(tab[:, 0].astype(np.int64), A.frames_at(h.hits[: len(tab), 0], A.FINE, fps)), fps
    g60, g30 = A.with_drops(h, [], fps=60), A.with_drops(h, [], fps=30)
    w60, w30 = badge.kick_weights(g60, rows[60]), badge.kick_weights(g30, rows[30])
    on60, on30 = np.flatnonzero(w60), np.flatnonzero(w30)
    assert len(on60) == len(on30) and np.allclose(w60[on60], w30[on30], atol=1e-6), (len(on60), len(on30))

    # One transient, a kick under a held bass (its punch up 25 dB and down 22, the low band hardly rising): the same
    # weight with no beat known anywhere and in a stretch of a moving tempo where no beat is clear.
    H = np.array([[60, 0.5, 0.6, 0.0, 25.0, 22.0], [120, 1.0, 1.0, 1.0, 20.0, 20.0]], np.float32)
    f = SimpleNamespace(fps=60, n=600, hits=H, hit_ticks=np.array([240, 480]), s={"bass": np.full(600, 0.8, np.float32)},
                        events=[], drops=[], rings=[])
    unknown = A.Beats(None)
    moving = A.Beats((0.5, 0.0, 0.5), [None, (8.0, 0.4, 0.0, 0.4)], start=2.0)
    assert np.isnan(moving.offset(np.array([1.0]))[0]) and unknown.offset(1.0) is None
    weights = []
    for beats in (unknown, moving):
        f.beats = beats
        weights.append(gl.hit_table(f)[:, 5])
    assert weights[0][0] > 0 and np.array_equal(weights[0], weights[1]), weights


# ------------------------------------------------------------------ 5b. the channel's own look

def test_channel_look():
    """The "default" look: asked for and never picked, its two colour modes, what it gets of the
    cover, and that a song's look is remembered outside the video folder."""
    L, C = importlib.import_module("stviz.looks"), importlib.import_module("stviz.cover")
    from PIL import Image
    c, man = cfg(), gl.manifest()
    assert man["emblem"]["roles"] == ["optin"] and man["emblem"].get("disc_art") == "emblem", man.get("emblem")
    v4 = man["default_v4"]
    # Glasswing and Cymatics are looks of their own, under Pick, not versions of Default (the owner, 2026-12-15)
    assert v4["roles"] == ["pick"] and man["cymatics"]["roles"] == ["pick"], (v4, man["cymatics"])
    assert v4["disc_art"] == "emblem" and v4["rings"] == ["none"], v4
    assert v4["title"] == "Glasswing", v4["title"]                    # its name; its id stays default_v4
    for name in ("d4", "v4", "default4", "Default v4", "default_v4", "Glasswing", "glasswing"):
        assert L.resolve(name, c) == "default_v4", name
    assert man["periapsis"]["title"] == "Gargantua" and L.resolve("Gargantua", c) == "periapsis"   # renamed the same way
    assert L.resolve("default", {**c, "look": {**c["look"], "default": "default_v4"}}) == "default_v4"

    # asking for a look: random, default, or a visual by name
    assert L.resolve(None, c) is None and L.resolve("random", c) is None and L.resolve("", c) is None
    assert L.resolve("default", c) == "emblem" and L.resolve(" D ", c) == "emblem" and L.resolve("ocean", c) == "ocean"
    for bad in ("nope", "circle_bars", "_disctest"):
        try:
            L.resolve(bad, c)
        except ValueError:
            continue
        raise AssertionError(f"resolve({bad!r}) should raise ValueError")

    rng = random.Random(3)
    picks = {L.choose("x", True, c, {}, rng, mood=(rng.random(), rng.random())).main for _ in range(300)}
    assert not {"emblem", "default_v4", "cymatics"} & picks and len(picks) >= 8, f"the channel look is never picked by itself: {picks}"
    pinned = next(iter(c["look"].get("pin", {})), "x")                 # asking beats a pin
    lk = L.choose(pinned, True, c, {}, rng, want="emblem")
    assert (lk.main, lk.circle, lk.palette) == ("emblem", "circle_none", c["look"].get("emblem_colors", "cover")), lk
    assert L.choose("x", True, c, {}, rng, want="ocean").main == "ocean"
    own = {**c, "look": {**c["look"], "emblem_colors": "emblem"}}
    assert L.choose("x", True, own, {}, rng, want="emblem").palette == "emblem"
    kept = L.keep(L.Look("emblem", None, "emblem", 0.5, "circle_none"), "x", True, c, {}, rng)
    assert (kept.main, kept.palette, kept.seed, kept.circle) == ("emblem", "emblem", 0.5, "circle_none"), kept

    # the menu's second question: Enter = random, d = default, a name, and a typo asks again
    M, builtins = importlib.import_module("stviz.__main__"), importlib.import_module("builtins")
    answers, real = iter(["oceann", "d", "", "Ocean"]), builtins.input
    builtins.input = lambda prompt="": next(answers)
    try:
        assert M._ask_look(c, 3) == "emblem" and M._ask_look(c, 1) is None and M._ask_look(c, 1) == "ocean"
    finally:
        builtins.input = real

    # a song's look is remembered outside the video folder
    with tempfile.TemporaryDirectory() as d:
        book = Path(d) / "looks.json"
        L.remember(kept, "A & B (x)", book)
        L.remember(lk, "Other", book)
        assert L.recall("A & B (x)", book) == kept and L.recall("Other", book) == lk and L.recall("none", book) is None

    # colour: the emblem in a cover's colours, or the cover in the emblem's
    red, em = Image.new("RGB", (200, 200), (200, 30, 30)), C.emblem()
    lab = lambda im: C.oklab((np.asarray(im.resize((64, 64)), float) / 255) ** 2.2)
    re = C.recolor(em, red)
    px = np.asarray(re.resize((64, 64)), float)
    assert px[..., 0].mean() > 1.5 * px[..., 2].mean(), "the emblem must take a red cover's red"
    assert abs(lab(re)[..., 0].mean() - lab(em)[..., 0].mean()) < 0.02, "and keep its lightness"
    assert C.colors(red, "emblem") == C.emblem_palette() and C.colors(red, "cover") == C.palette(red)
    assert C.colors(red, "static") is None
    back, spr = C.dress(red, man["emblem"], "emblem", 100)
    assert back.size == (1920, 1080) and spr.size == (102, 102) and spr.mode == "RGBA", (back.size, spr.size)
    assert np.asarray(back, float)[..., 2].mean() > 90, "the cover must be pulled into the emblem's colours"
    art, spr2 = C.dress(red, man["ocean"], "cover", 100)
    assert art.size[0] == art.size[1] >= 2560 and spr2.size == (102, 102), "every other world: the cover's square, the cover in the disc"
    # A world has a badge in its middle only when the song picks one in its Colors sheet (the owner, 2026-12-15): in the
    # look's colours, as in the Default looks, unless Settings keep badges in their own (badge_recolor; 2026-12-20)
    def world(disc, sid="ocean", own=False, **kw):
        return C.dress(red, man[sid], kw.pop("pal", "cover"), 100, disc=disc, memo=memo, badge_recolor=not own, cover_recolor=False, **kw)
    memo = {}
    assert world(None)[1] is world("cover")[1] and np.array_equal(np.asarray(world(None)[1]), np.asarray(spr2)), "else the cover"
    badge = np.asarray(C.sprite(C.emblem(""), 100, rim=0.0))
    assert np.array_equal(np.asarray(world("waveform", own=True)[1]), badge), "WaveForm's badge, in its own colours"
    mine = np.asarray(world("waveform")[1])
    assert np.array_equal(mine, np.asarray(C.sprite(C.recolor(C.emblem(""), red), 100, rim=0.0))), "in the cover's colours, as the Default looks"
    assert mine[..., 0].astype(float).sum() > 1.5 * mine[..., 2].astype(float).sum(), "WaveForm's badge in a red cover's red"
    turned = C.tune(C.palette(red), {"hue": 180.0})                       # the song's own colours
    assert np.array_equal(np.asarray(world("waveform", pal_colors=turned, tuned=True)[1]),
                          np.asarray(C.sprite(C.recolor(C.emblem(""), red, C.palette_hues(turned)), 100, rim=0.0))), "in the song's own colours"
    named = next(iter(gl.palette_hex()))
    assert np.array_equal(np.asarray(world("waveform", pal=named)[1]),
                          np.asarray(C.sprite(C.recolor(C.emblem(""), red, C.palette_hues(gl.palette_hex()[named])), 100, rim=0.0))), "a named palette's"
    assert world("waveform")[0] is world(None)[0], "a world with a disc keeps the cover behind it"
    big = np.asarray(world("waveform", "nebula", own=True)[0], float)     # nebula paints the cover itself: the badge there
    assert man["nebula"]["cover"] == "world" and big[..., 2].mean() > 1.5 * big[..., 0].mean(), "the badge, not the red cover"
    assert np.array_equal(np.asarray(world("waveform", "nebula")[0]), np.asarray(C.enlarge(C.recolor(C.emblem(""), red)))), "its badge, in the look's colours"
    # The Default looks: the badge in their colours, or with the switch off in its own; and the cover in the middle as it
    # is, or with Settings' cover_recolor laid into the look's colours (tint: a quarter of the way to its own, three
    # quarters to any others), in a world's disc and in what it paints of the cover.
    em_mid = lambda pal, **kw: C.dress(red, man["emblem"], pal, 100, badge="", memo={}, **kw)[1]
    assert np.array_equal(np.asarray(em_mid("cover", badge_recolor=True)), np.asarray(C.sprite(C.recolor(C.emblem(""), red), 100, rim=0.0)))
    assert np.array_equal(np.asarray(em_mid("cover", badge_recolor=False)), badge), "the switch off: its own colours, in the Default looks too"
    assert np.array_equal(np.asarray(em_mid("emblem", badge_recolor=True)), badge), "Cyan and violet: the badge as drawn"
    calm = C.dress(red, man["ocean"], "cover", 100, memo={}, badge_recolor=True, cover_recolor=True)
    assert np.array_equal(np.asarray(calm[1]), np.asarray(C.sprite(C.tint(red, C.palette(red), 0.25), 100))), "its own colours: calmed"
    assert np.array_equal(np.asarray(calm[0]), np.asarray(C.enlarge(C.square(C.tint(red, C.palette(red), 0.25))))), "and what the world shows of it"
    cyan = np.asarray(C.dress(red, man["ocean"], "cover", 100, turned, memo={}, tuned=True, cover_recolor=True)[1], float)
    mid = cyan[40:60, 40:60, :3].mean(axis=(0, 1))
    assert mid[2] > mid[0] + 60 and mid.max() - mid.min() > 60, f"a red cover in turned colours: cyan, not red and not grey: {mid}"
    assert np.array_equal(np.asarray(world("cover", pal_colors=turned, tuned=True)[1]), np.asarray(spr2)), "off: the cover as it is"
    em_cover = np.asarray(C.dress(red, man["emblem"], "emblem", 100, disc="cover", memo={}, cover_recolor=True)[1])
    assert np.array_equal(em_cover, np.asarray(C.sprite(C.tint(red, C.emblem_palette(), 0.75), 100))), "a Default look's cover, in its colours"
    assert np.array_equal(np.asarray(C.dress(red, man["emblem"], "emblem", 100, disc="cover", memo={}, cover_recolor=False)[1]),
                          np.asarray(C.sprite(red, 100))), "off: as it is"

    # the picture: the emblem in the disc, the cover behind
    f = A.analyze_pcm(A.synth_song(), 30)
    eng = gl.Engine(320, 180, samples=1)
    sc, ring = eng.load("emblem"), eng.load("circle_none")
    assert sc.rings == ["none"], sc.rings
    back, spr = C.dress(red, sc.meta, "cover", gl.cover_px(180, sc))
    eng.set_art(back)
    eng.set_cover(spr)
    px = np.frombuffer(eng.frame(f, 21 * 30, sc, pal=gl.hex_to_linear(C.palette(red)), seed=0.5, circle=ring), np.uint8)
    px = px.reshape(180, 320, 3).astype(int)
    assert px[80:100, 150:170].mean() > 12, f"the emblem must be in the disc: {px[80:100, 150:170].mean():.1f}"
    assert 1.0 < px.mean() < 200.0, f"frame is black or blown out (mean {px.mean():.1f})"
    # the app's pictures of a world (stviz.api stills) take the song's pick too
    from types import SimpleNamespace
    oc = eng.load("ocean")
    _, mid = importlib.import_module("stviz.preview").pictures(SimpleNamespace(art=red), SimpleNamespace(tuning={"badge": "waveform"}, palette="cover"),
                                                               180, oc, memo={})
    mark = C.recolor(C.emblem(""), red) if C._settings_recolor()[0] else C.emblem("")       # as Settings have it
    assert np.array_equal(np.asarray(mid), np.asarray(C.sprite(mark, gl.cover_px(180, oc), rim=0.0))), "a world's still: the badge picked"

    # The v4 badge is lit in place, never through the cover. A badge's printed equalizer plays the music in every
    # Default look, and only for a song whose colours have it play (the Colors sheet: off unless chosen; others use the app).
    # Use two banks of synthetic LEDs so this also runs without a custom logo.
    from PIL import ImageDraw
    mark = Image.new("RGB", (512, 512), (146, 146, 146))
    pen = ImageDraw.Draw(mark)
    for y in range(120, 208, 8):
        for r in (y, 511 - y):
            pen.line((180, r, 332, r), fill="black", width=2)
    memo = {}
    with tempfile.TemporaryDirectory() as d:
        path = Path(d) / "meter.png"
        mark.save(path)

        def middle(meta, disc, equalizer=True):
            return C.dress(red, meta, "emblem", 100, disc=disc, memo=memo, equalizer=equalizer)[1]

        meter = middle(v4, str(path))
        assert meter.info["badge_light"] == 2
        assert middle(v4, str(path), equalizer=False).info["badge_light"] == 1, "not chosen: Glasswing's own light only"
        assert middle(v4, "waveform").info["badge_light"] == 1
        assert "badge_light" not in middle(v4, "cover").info
        for other in ("emblem", "default_v2", "default_v3"):
            m = gl.scene_meta(other)
            assert m.get("disc_meter") and middle(m, str(path)).info["badge_light"] == 2, other
            assert "badge_light" not in middle(m, str(path), equalizer=False).info, other
            assert "badge_light" not in middle(m, "waveform").info, other
        assert "badge_light" not in middle(gl.scene_meta("ocean"), str(path)).info, "a world's badge never plays"
        assert C.has_equalizer(str(path)) and not C.has_equalizer("")
        assert gl.scene_meta("ocean").get("disc_meter") is None
        assert C.tuning({"equalizer": True}) == {"equalizer": True} and C.tuning({"equalizer": False}) is None
        assert not C.recolored({"equalizer": True, "badge": "cover"}), "playing the equalizer changes no colour"
        try:
            C.tuning({"equalizer": "yes"})
            raise AssertionError("a song's equalizer is true or false")
        except ValueError:
            pass
    eng.set_cover(meter)
    glass = eng.load("default_v4")

    def lit(level):
        f.spec.fill(level)
        img = eng.frame(f, 21 * 30, glass, pal=gl.palettes()["static"], seed=0.5, circle=ring)
        return np.frombuffer(img, np.uint8).reshape(180, 320, 3).astype(float)

    delta = lit(1.0) - lit(0.0)
    assert delta[75:81, 157:163].mean() > 35, "the badge's meter should follow the spectrum"
    assert abs(delta[88:92, 157:163]).max() < 5, "the lettering should stay steady"
    eng.set_cover(None)
    assert eng.badge_light == 0
    eng.close()

    # The meter's bars are the shader's own LEDs on a plate that covers the printed ones (default_v4.glsl, meter).
    # The owner, 2026-12-14: a bar's height must not stop where the printed bar did, and no light in a bar's empty
    # part ("thin needles of light"). On a dark badge all the light in the disc is the meter's, so both are measured:
    # at full level every column is lit as far as it fits under the badge's ring, each column is lit from the bottom
    # up with at most one LED coming on at its top, and nothing is lit outside those LEDs but their own small glow.
    # 27 columns, as many bars as the print has (the owner, of 23: "add a few more bars ... you are missing some").
    PITCH, STEP, ROWS, COLS, LED = 0.0615, 0.0302, 18, 13, (0.350, 0.400)       # the shader's M_* constants
    RAIL, FIRST, RING = (0.127, 0.165), 0.006, 0.89
    W, H = 1920, 1080
    dark = Image.new("RGB", (512, 512))
    pen = ImageDraw.Draw(dark)
    for top in (120, 304):                                  # as much of a print as cover._stacked_bars asks for
        pen.rectangle((200, top, 312, top + 88), fill=(200, 200, 200))
        for y in range(top, top + 89, 8):
            pen.line((200, y, 312, y), fill="black", width=2)
    big = gl.Engine(W, H, samples=1)
    big.react = {"camera": 0.0}                             # no zoom on the kick: the grid stands where the disc is
    haze, gl.HOUSE["cover_haze"] = gl.HOUSE["cover_haze"], 0.0   # the picture's bloom over the badge is not the meter's
    try:
      ring = big.load("circle_none")
      for sid in ("default_v4", "emblem", "default_v2", "default_v3"):     # every Default look plays the same meter
        glass = big.load(sid)
        with tempfile.TemporaryDirectory() as d:
            dark.save(Path(d) / "dark.png")
            spr = C.dress(red, gl.scene_meta(sid), "emblem", gl.cover_px(H, glass), disc=str(Path(d) / "dark.png"), memo={},
                          equalizer=True)[1]
        assert spr.info["badge_light"] == 2, sid
        big.set_cover(spr)
        bands, mids = np.arange(128) / 127.0, 0.085 + 0.803 * np.arange(COLS + 1) / COLS

        def shot(levels):
            """The frame with each column's band at its level, flat in time: the brightest channel, 0..255."""
            f.spec[:] = np.interp(bands, mids, levels).astype(np.float32)[None, :]
            img = big.frame(f, 21 * 30, glass, pal=gl.palettes()["static"], seed=0.5, circle=ring)
            return np.frombuffer(img, np.uint8).reshape(H, W, 3).astype(float).max(axis=2)

        zero, on = shot(np.zeros(COLS + 1)), shot(np.ones(COLS + 1))
        on -= zero
        R = big._disc["u_disc"][2] * H / 2                  # the disc's radius in pixels, this frame

        def room(col):                                      # the rows that fit under the ring: the shader's meterRoom
            xo = (abs(col) + LED[0]) * PITCH
            return min(ROWS, int(np.floor((np.sqrt(RING * RING - xo * xo) - RAIL[1] - FIRST) / STEP)))

        def box(col, row, lower, grow=-1.0):
            """A LED's pixels: its inside (the antialiased border left out), or with `grow` pixels round it."""
            half = LED[0] * PITCH * R + grow
            a = (RAIL[lower] + FIRST + (row + 0.5 - LED[1]) * STEP) * R - grow
            b = (RAIL[lower] + FIRST + (row + 0.5 + LED[1]) * STEP) * R + grow
            y0, y1 = (H / 2 + a, H / 2 + b) if lower else (H / 2 - b, H / 2 - a)
            x = W / 2 + col * PITCH * R
            return slice(int(np.ceil(y0)), int(np.floor(y1)) + 1), slice(int(np.ceil(x - half)), int(np.floor(x + half)) + 1)

        cells = [(lower, col, row) for lower in (0, 1) for col in range(-COLS, COLS + 1) for row in range(room(col))
                 if not (lower and col in (4, 5) and row < 3)]   # the wordmark's tail passes in front of these
        assert [room(c) for c in range(COLS + 1)] == [ROWS] * 9 + [16, 14, 12, 9, 5]
        for lower, col, row in cells:                       # full: every LED a column has is lit, at any height, and
            least = 30 if row >= 2 else 12                  # brighter than unlit even on the rail, in the rail's glow
            assert on[box(col, row, lower)].min() > least, f"{sid}: at full level column {col} is dark in row {row}"
        yy, xx = np.mgrid[0:H, 0:W]
        disc = np.hypot(xx + 0.5 - W / 2, yy + 0.5 - H / 2) < 0.93 * R
        rng = np.random.default_rng(7)
        tests = [np.linspace(0.2, 1.0, COLS + 1), np.linspace(1.0, 0.2, COLS + 1), np.arange(COLS + 1) % 2 * 1.0,
                 1.0 - np.arange(COLS + 1) % 2] + [rng.uniform(0.0, 1.0, COLS + 1) for _ in range(4)]
        for levels in tests:
            img = shot(levels) - zero
            lit, tops = np.zeros((H, W), bool), {}
            for col in (4, 5):                              # behind the wordmark's tail: not weighed either way
                for row in range(3):
                    lit[box(col, row, 1, grow=6.0)] = True
            for lower, col, row in cells:
                a, ref = img[box(col, row, lower)], on[box(col, row, lower)]
                state = "0" if a.max() <= 2.0 else "2" if a.mean() > 0.9 * ref.mean() else "1"
                tops.setdefault((lower, col), []).append(state)
                if state != "0":
                    lit[box(col, row, lower, grow=6.0)] = True
            for (lower, col), states in tops.items():
                s = "".join(states).rstrip("0")
                assert "0" not in s and s.rstrip("1").strip("2") == "" and s.count("1") <= 1 + (s[:1] == "1"), \
                    f"column {col} is not lit from the bottom up with one LED coming on: {''.join(states)}"
            for col in range(-COLS + 1, COLS):              # a bar's count never depends on its neighbours'
                assert "".join(tops[0, col]) == "".join(tops[0, -col]), f"columns {col} and {-col} differ"
            stray = np.where(disc & ~lit, img, 0.0)
            assert stray.max() <= 3.0, f"{sid}: light outside the lit LEDs and their glow: {stray.max():.0f} of 255 at " \
                                       f"{np.unravel_index(stray.argmax(), stray.shape)}"
        assert sum(len("".join(v).rstrip("0")) for v in tops.values()) > 100, "the last spectrum lit hardly anything"
    finally:
        gl.HOUSE["cover_haze"] = haze
        big.close()


def test_clock():
    """A look's own clock (gl.clock, scene meta "clock"): never backwards, at the paces it was given, the same at
    every frame rate, and its last 4.27 s as the shaders get them (u_clock_ago, for common.glsl clock_age). Default
    v4's wings travel on one (the owner, 2026-12-14: "the slow wing flow in calm parts like v1 does"): in a calm
    passage they move a fifth as fast as in a drop, where they move as they did."""
    pace = gl.scene_meta("default_v4")["clock"]
    calm, loud = pace[0] + pace[1] * gl.FLOW_SLOWEST, pace[2]
    assert 0.1 < calm < 0.25 * loud, f"in a calm passage the wings go at {calm:.2f}, in a drop at {loud:.2f}"
    took = {}
    for fps in (30, 60):
        f = A.analyze_pcm(A.synth_song(), fps)
        w = gl.clock(f, pace)
        assert np.allclose(gl.clock(f), f.s["flow"]), "a look without a clock of its own is on the musical clock"
        assert np.all(np.diff(w) > 0), "a clock never stands still or runs backwards"
        step, drop = np.diff(w) * fps, f.s["drop"][1:]
        out = step[drop < 0.01]
        assert calm - 1e-6 <= out.min() and out.max() <= pace[0] + pace[1] * 1.6 + 1e-6, (out.min(), out.max())
        assert abs(step[drop > 0.999] - loud).max() < 0.01, "inside a drop the clock runs at the drop's pace"
        took[fps] = w[25 * fps] - w[5 * fps]
        every = 8 * fps // 60                                # frames between two readings of u_clock_ago
        for i in (0, 5, 10 * fps, 21 * fps, len(w) - 1):
            ago = gl.clock_ago(w, i, fps, calm)
            assert len(ago) == gl.CLOCK_AGO and ago[0] == 0 and np.all(np.diff(ago) > 0), ago
            for k in (1, 7, 32):
                j = i - k * every                            # before the song the clock ran at its slowest
                want = w[i] - w[j] if j >= 0 else w[i] - w[0] + calm * -j / fps
                assert abs(ago[k] - want) < 1e-9, (fps, i, k, ago[k], want)
    assert abs(took[30] - took[60]) < 0.02, f"the clock reads the same at every frame rate: {took}"

    # The wings are on it, and only the wings: the same frame with the look's clock a quarter of a second further on
    # is the same picture but for them. (So their pace is the clock's: slow in a calm passage, as above.)
    f = A.analyze_pcm(A.synth_song(), 30)
    eng = gl.Engine(640, 360, samples=1)
    try:
        glass, ring = eng.load("default_v4"), eng.load("circle_none")
        assert glass.prog.get("u_clock", None) is not None and glass.prog.get("u_clock_ago", None) is not None
        read = eng._clock

        def shot(ahead):
            eng._clock = lambda f, i, sc: (lambda now, step, ago: (now + ahead, step, ago))(*read(f, i, sc))
            img = eng.frame(f, 30 * 30, glass, pal=gl.palettes()["static"], seed=0.5, circle=ring)
            return np.frombuffer(img, np.uint8).reshape(360, 640, 3).astype(float).max(axis=2)

        change = np.abs(shot(0.25) - shot(0.0))
        yy, xx = np.mgrid[0:360, 0:640]
        x, y = np.abs(xx + 0.5 - 320) / 180, np.abs(yy + 0.5 - 180) / 180
        wings, middle = (x > 0.8) & (x < 1.5) & (y < 0.6), np.hypot(x, y) < 0.42
        assert change[wings].mean() > 1.0, f"the wings should move with the look's clock: {change[wings].mean():.2f}"
        assert change[middle].max() <= 2.0, f"the badge and the fins round it are not on that clock: {change[middle].max():.0f}"
    finally:
        eng.close()


def test_cover_fit():
    """A song's own cover fit, vignette and cover brightness (the Appearance sheet; the owner, 2026-12-15: "most art is
    square and tops and bottoms get cut off a lot", 2026-12-16: "can cover art brightness settings be added"). Fit 0,
    vignette 1 and brightness 1 are the looks as they were made, to the bit. Fit 1 shows the whole cover with dark sides,
    in the channel looks' backdrop and in a world's cover_stage alike. The vignette darkens the picture's edges more or
    less, and never its middle. The brightness lights the cover behind a channel look more or less, and leaves a world
    that does not spread the cover alone."""
    from types import SimpleNamespace
    from PIL import Image
    C, preview = importlib.import_module("stviz.cover"), importlib.import_module("stviz.preview")
    t = C.tuning({"fit": 0.5, "vignette": 1.4, "brightness": 0.8, "hue": 0})
    assert t == {"fit": 0.5, "vignette": 1.4, "brightness": 0.8} and not C.recolored(t) and C.framing(t) == (0.5, 1.4, 0.8), t
    assert C.tuning({"fit": 0, "vignette": 1, "brightness": 1}) is None and C.framing(None) == (0.0, 1.0, 1.0), "as made: nothing of its own"
    for bad in ({"fit": 1.5}, {"vignette": -0.1}, {"fit": True}, {"brightness": 2.5}, {"brightness": "1"}):
        try:
            C.tuning(bad)
        except ValueError:
            continue
        raise AssertionError(f"{bad} was taken")
    sq = Image.new("RGB", (900, 900), (200, 60, 30))
    cols = C.palette(sq)
    assert np.array_equal(np.asarray(C.backdrop(sq, cols, 0.25)), np.asarray(C.backdrop(sq, cols, 0.25, fit=0.0)))
    whole = np.asarray(C.backdrop(sq, cols, 0.25, fit=1.0), float)
    assert whole.shape == (1080, 1920, 3) and whole[:, :420].max() == 0 and whole[:, -420:].max() == 0, "dark at its sides"
    assert whole[0, 960].sum() > 100 and whole[-1, 960].sum() > 100, "the whole of it, top to bottom"
    assert whole[540, 425].sum() < 0.5 * whole[540, 960].sum(), "its edges dissolve into the dark"
    # the channel looks get it through preview.pictures, as the app's pictures are made
    em = SimpleNamespace(meta=gl.scene_meta("emblem"), disc=gl.disc_spec(gl.scene_meta("emblem"))[0])
    back = preview.pictures(SimpleNamespace(art=sq), SimpleNamespace(tuning={"fit": 1.0}, palette="cover"), 180, em, memo={})[0]
    assert np.array_equal(np.asarray(back), whole.astype(np.uint8)), "the song's fit in the backdrop"
    assert gl.scene_meta("emblem")["backdrop"] and gl.scene_meta("crystal")["backdrop"] and not gl.scene_meta("ocean")["backdrop"]

    f = A.analyze_pcm(A.synth_song(), 30)
    pal = gl.palettes()["static"]
    eng = gl.Engine(480, 270, samples=1)
    try:
        eng.set_art(sq)
        scene, i = eng.load("crystal"), 21 * f.fps

        def draw(fit=0.0, vignette=1.0):
            eng.cover_fit, eng.vignette = fit, vignette
            out = np.frombuffer(eng.frame(f, i, scene, pal=pal, seed=0.37), np.uint8).reshape(270, 480, 3).astype(float)
            return np.frombuffer(scene.tex[0].read(), np.float16).reshape(270, 480, 4).astype(float), out

        (w0, o0), (w1, _) = draw(), draw(fit=1.0)
        assert np.array_equal(draw()[0], w0), "the same frame twice"
        strip = (slice(120, 150), slice(80, 100))                       # outside the whole cover, inside the frame's border
        assert w0[strip][..., 0].mean() - w1[strip][..., 0].mean() > 0.003, "cover_stage keeps the cover off its sides"
        corner, middle = (slice(0, 24), slice(0, 24)), (slice(130, 140), slice(235, 245))
        dark, none = draw(vignette=2.0)[1], draw(vignette=0.0)[1]
        assert none[corner].mean() > o0[corner].mean() + 2 and dark[corner].mean() < o0[corner].mean() - 2, "the vignette"
        assert abs(dark[middle].mean() - o0[middle].mean()) < 1.5 and abs(none[middle].mean() - o0[middle].mean()) < 1.5, "the middle"
    finally:
        eng.close()

    # The brightness: the cover behind a channel look, from its backdrop picture (art_soft and art_cap), more or less lit;
    # a world that does not spread the cover keeps its own ghost of it, and 1 is every look as it was made.
    y, x = np.mgrid[0:270, 0:480]
    outside = ((x - 240) ** 2 + (y - 135) ** 2) > 100 ** 2                # round the badge, where the cover shows
    for look, behind in (("emblem", True), ("nebula", False)):
        eng = gl.Engine(480, 270, samples=1)
        try:
            eng.set_art(C.backdrop(sq, cols, 0.25) if behind else sq)
            scene, i = eng.load(look), 21 * f.fps

            def lit(k):
                eng.cover_light = k
                return np.frombuffer(eng.frame(f, i, scene, pal=pal, seed=0.37), np.uint8).reshape(270, 480, 3).astype(float)

            one = lit(1.0)
            assert np.array_equal(lit(1.0), one), f"{look}: the same frame twice"
            if behind:
                low, high = lit(0.5)[outside].mean(), lit(1.5)[outside].mean()
                assert low < one[outside].mean() - 1 and high > one[outside].mean() + 1, f"{look}: brightness {low:.1f} {one[outside].mean():.1f} {high:.1f}"
            else:
                assert np.array_equal(lit(2.0), one), f"{look}: a world without the cover behind keeps its light"
        finally:
            eng.close()


def test_particles():
    """A second draw adds light in the same coordinate system. It cannot
    touch the badge or visibility, or depend on which frame we drew last."""
    f = A.analyze_pcm(A.synth_song(), 30)
    pal = gl.palettes()["static"]
    eng = gl.Engine(480, 270, samples=2)
    try:
        scene, ring = eng.load("magnetar"), eng.load("circle_none")
        count = scene.particles
        assert count > 0 and not ring.particles

        def read(i, n, seed=0.0):
            scene.particles = n
            eng.frame(f, i, scene, pal=pal, seed=seed, circle=ring)
            return np.frombuffer(scene.tex[0].read(), np.float16).reshape(270, 480, 4).astype(float)

        i = 21 * f.fps
        base, lit = read(i, 0), read(i, count)
        assert np.isfinite(lit).all()
        assert np.array_equal(base[..., 3], lit[..., 3]), "particles changed disc visibility"
        delta = lit[..., :3] - base[..., :3]
        yy, xx = np.mgrid[:270, :480]
        r = np.hypot(yy - 134.5, xx - 239.5) / 135
        assert np.abs(delta[r < 0.33]).max() == 0, "light leaked under the badge"
        assert delta[r > 0.7].mean() > 0.001, "missing outer field"
        assert np.abs(read(i, count, 1.0) - lit).mean() > 0.001, "seed did not change the field"
        read(0, count)
        assert np.allclose(read(i, count), lit, atol=0.002, rtol=0.02), "particles left a trail across a seek"
    finally:
        eng.close()


def test_growth():
    """Heartwood's memory of a song (stviz/growth.py): the tree only grows, faster where it is loud, the same at every
    frame rate, and a note stays where it was played."""
    G = importlib.import_module("stviz.growth")
    song = A.synth_song()
    trees = {fps: G.Growth(A.analyze_pcm(song, fps)) for fps in (60, 30)}
    f, t = A.analyze_pcm(song, 60), trees[60]
    assert t.grown[0] == 0 and abs(t.grown[-1] - 1) < 1e-9 and (np.diff(t.grown) > 0).all(), "the tree shrank or stood still"
    assert t.rings.shape == (G.ROWS, G.COLS) and t.rings.dtype == np.uint8 and t.rings.any()
    assert (t.rings == trees[30].rings).all() and all(t.at(2 * i, 60) == trees[30].at(i, 30) for i in range(0, f.n // 2, 97))
    level = f.spec.mean(1)
    pace = np.gradient(t.grown)
    assert pace[level > np.percentile(level, 80)].mean() > 1.5 * pace[level < np.percentile(level, 20)].mean(), "loud music grows it no faster"
    i = int(level.argmax())
    row = min(int(t.grown[i] * G.ROWS), G.ROWS - 1)
    heard = f.spec[i].reshape(G.COLS, -1).mean(1) * 255
    assert (t.rings[row] >= heard - 1).all(), "the loudest moment is not in its step"
    src = (gl.SH / "scenes" / "heartwood.glsl").read_text(encoding="utf-8")
    assert "uniform sampler2D u_memory" in src and "uniform float u_grown" in src


def test_wingbeat():
    """When Phoenix beats its wings (stviz/wingbeat.py): on every kick, up again when the next one lands, by itself where
    there are none, the same at every frame rate; and the shader takes as many beats as it is told of."""
    W = importlib.import_module("stviz.wingbeat")
    song = A.synth_song()
    flights = {}
    for fps in (60, 30):
        f = A.analyze_pcm(song, fps)
        table = gl.hit_table(f)
        beats = flights[fps] = W.strokes(table, fps, f.duration)
        starts, lasts = beats[:, 0], beats[:, 1]
        assert starts[0] < W.APART + 1e-6 and np.allclose(starts[:-1] + lasts[:-1], starts[1:]), "a beat does not end where the next begins"
        assert lasts.max() <= W.GLIDE + 1e-6 and lasts.min() > W.APART - 1e-6
        kicks = table[table[:, 5] >= W.LIGHT, 0] / fps
        assert len(kicks) > 10 and all(np.abs(starts - k).min() <= W.APART for k in kicks), "a kick moves no wing"
        own = beats[beats[:, 2] != W.IDLE, 0]
        assert all(np.abs(kicks - s).min() < 1e-6 for s in own), "a heavy beat without a kick"
    a, b = (flights[fps][flights[fps][:, 2] != W.IDLE, 0] for fps in (60, 30))
    assert len(a) == len(b) and np.abs(a - b).max() <= 1 / 30 + 1e-6, "another frame rate beats at other times"
    rows = W.at(flights[60], 10.0)
    begun = 10.0 - rows[:, 0]
    assert rows.shape == (W.ROWS, 4) and (np.diff(rows[:, 0]) > 0).all() and rows[0, 0] < rows[0, 1], "not the newest beats"
    assert np.allclose(np.sort(begun), flights[60][flights[60][:, 0] <= 10.0, 0][-W.ROWS:], atol=1e-4)
    assert (W.at(W.strokes(np.zeros((0, 8)), 60, 12.0), 0.0)[0] == np.float32([0, 12 / 7, W.IDLE, 0])).all(), "a song without kicks"
    assert f"uniform vec4 u_strokes[{W.ROWS}]" in (gl.SH / "scenes" / "phoenix.glsl").read_text(encoding="utf-8")


def test_voltage():
    """Voltage's electricity is worked out a song ahead (stviz/voltage.py) and read by its shader: the two agree on the
    table, a strike is on its drum's frame at every frame rate, the sky answers the volume, the badge stays clean."""
    V = importlib.import_module("stviz.voltage")
    declared = (gl.SH / "lib" / "common.glsl").read_text(encoding="utf-8")
    assert f"u_discharge[{V.ROWS}]" in declared, "common.glsl's u_discharge and voltage.ROWS differ"
    song = A.synth_song()
    tables = {}
    for fps in (60, 30):
        f = A.analyze_pcm(song, fps)
        eng = gl.Engine(480, 270, samples=2)
        try:
            scene, ring, pal = eng.load("voltage"), eng.load("circle_none"), gl.palettes()["static"]

            def read(i, n):
                scene.particles = n
                eng.frame(f, i, scene, pal=pal, seed=0.37, circle=ring)
                return np.frombuffer(scene.tex[0].read(), np.float16).reshape(270, 480, 4).astype(float)

            count, i = scene.particles, f.events[0][0] + 1                # just after the drop has struck
            base, lit = read(i, 0), read(i, count)
            read(0, count)
            assert np.allclose(read(i, count), lit, atol=0.002, rtol=0.02), "the strike depends on the frame drawn before it"
            assert np.isfinite(lit).all() and (lit[..., 3] == 1).all()
            yy, xx = np.mgrid[:270, :480]
            r = np.hypot(yy - 134.5, xx - 239.5) / 135
            delta = (lit - base)[..., :3]
            assert np.abs(delta[r < 0.36]).max() == 0, "a strike was drawn on the badge"
            assert delta[r > 0.6].mean() > 0.01, "the drop threw nothing at the cage"
            T = tables[fps] = eng._discharge
        finally:
            eng.close()
        assert T.shape == (f.n, V.ROWS, 4) and np.isfinite(T).all()
        arcs, sky = T[:, 4:4 + V.ARCS], T[:, 4 + 2 * V.ARCS:4 + 2 * V.ARCS + V.SKY]
        standing = ((arcs[..., 2] > 0) & (arcs[..., 3] <= 0)).sum(1)
        a = f.events[0][0]
        assert standing[a] >= 5 and standing[a] > standing[a - 1], f"{standing[a]} arcs on the drop's first frame"
        assert (arcs[a, :, 1][arcs[a, :, 2] > 0] == 0).sum() >= 4, "the drop's arcs are not its own frame's"
        assert standing[:10 * fps].max() <= 1, "a quiet passage holds arcs"
        light = (sky[..., 2] * (1 - sky[..., 3])).sum(1)
        quiet, loud = light[5 * fps:15 * fps].mean(), light[24 * fps:34 * fps].mean()
        assert 0 < quiet < 0.5 * loud, f"the sky does not answer the volume: {quiet:.2f} and {loud:.2f}"
        assert not T[int(51.5 * fps):, 4:].any(), "silence still has arcs"
    a, b = tables[60][::2], tables[30]
    n = min(len(a), len(b))
    count = lambda t: (t[:n, 4:4 + V.ARCS, 2] > 0).sum(1)
    assert np.abs(count(a) - count(b)).mean() < 0.25, "Draft and High strike differently"


# ----------------------------------------------------------------------------- 6. pipeline

def test_pipeline():
    P, L = importlib.import_module("stviz.pipeline"), importlib.import_module("stviz.looks")
    c = cfg()
    with tempfile.TemporaryDirectory() as d:
        song = Path(d) / "Test & Song (x).wav"                     # awkward characters on purpose
        out = Path(d) / "out" / "Test & Song (x).mp4"
        out.parent.mkdir()
        _wav(song, A.synth_song())
        f = P.prepare(song, c)
        assert f.fps == 30 and abs(f.duration - 52.0) < 0.6, "50 s of sound + 2 s tail; 6 s of silence trimmed"
        calls = []
        stats = P.render_song(song, out, c, f, L.Look(main="aurora", drop="blob", palette="static", seed=0.5,
                                                      circle="circle_bars"),
                              progress=lambda done, total: calls.append((done, total)))
        assert out.exists() and not list(out.parent.glob("*.part*")), "temp file left behind"
        assert calls and calls[-1] == (f.n, f.n) and stats["frames"] == f.n

        v = _probe(out, "v:0", "codec_name,width,height,pix_fmt,r_frame_rate,nb_frames,"
                               "color_range,color_space,color_transfer,color_primaries")
        assert (v["codec_name"], v["width"], v["height"], v["pix_fmt"], v["r_frame_rate"]) == ("h264", 320, 180, "yuv420p", "30/1"), v
        assert (v["color_range"], v["color_space"], v["color_transfer"], v["color_primaries"]) == ("tv", "bt709", "bt709", "bt709"), v
        assert abs(int(v["nb_frames"]) - f.n) <= 1, v
        a = _probe(out, "a:0", "codec_name,channels")
        assert a["codec_name"] == "aac" and a["channels"] == 2, a

        side = json.loads(out.with_suffix(".look.json").read_text(encoding="utf-8"))
        assert (side["main"], side["drop"], side["circle"], side["palette"], side["seed"]) == \
            ("aurora", "blob", "circle_bars", "static", 0.5), side
        assert len(side["drops"]) == 1 and abs(side["duration"] - f.duration) < 0.01 and side["quality"] == "test", side


def test_gpu_encoding():
    """[video] encoder = "gpu" (Settings' Encoding: Graphics card). Where a graphics card here can encode
    (encode.gpu_encoder), a song is encoded there and comes out as the CPU's would: H.264 High 4:2:0, BT.709 tags, every
    frame, AAC; the sidecar says which encoder. The check that a card's video shows what was rendered passes it and
    refuses one turned to a negative; a card's encoder that will not start leaves a video made on the CPU and a note
    saying why. Without such a card the CPU encodes, and the rest is checked all the same."""
    P, L = importlib.import_module("stviz.pipeline"), importlib.import_module("stviz.looks")
    E = importlib.import_module("stviz.encode")
    c = cfg()
    c["video"]["encoder"] = "gpu"
    W, H = 640, 360                                  # AMD's encoder will not start below about 384 wide (2026-12-12)
    c["quality"]["test"].update(width=W, height=H, gpu_qp=18)
    look = L.Look(main="aurora", drop=None, palette="static", seed=0.5)
    gpu = E.gpu_encoder()
    print(f"      graphics card encoder here: {gpu[0] + ' (' + gpu[1] + ')' if gpu else 'none'}")
    with tempfile.TemporaryDirectory() as d:
        song, out = Path(d) / "gpu.wav", Path(d) / "gpu.mp4"
        _wav(song, A.synth_song())
        f = P.prepare(song, c)
        stats = P.render_song(song, out, c, f, look)
        assert stats["encoder"] == E.describe(gpu, c["video"]["crf"], 18) and "encoder_note" not in stats, stats
        v = _probe(out, "v:0", "codec_name,profile,width,height,pix_fmt,nb_frames,color_range,color_space,color_transfer,color_primaries")
        assert (v["codec_name"], v["profile"], v["width"], v["height"], v["pix_fmt"]) == ("h264", "High", W, H, "yuv420p"), v
        assert (v["color_range"], v["color_space"], v["color_transfer"], v["color_primaries"]) == ("tv", "bt709", "bt709", "bt709"), v
        assert abs(int(v["nb_frames"]) - f.n) <= 1, v
        assert _probe(out, "a:0", "codec_name")["codec_name"] == "aac"
        assert json.loads(out.with_suffix(".look.json").read_text(encoding="utf-8"))["encoder"] == stats["encoder"]

        # The check: the frames of the video against their 16 x 9 luminance (here measured from the video itself).
        from stviz.preview import luminance_cells, thumb
        raw = subprocess.run(["ffmpeg", "-v", "error", "-i", str(out), "-vf",
                              "scale=in_color_matrix=bt709:in_range=tv:flags=accurate_rnd+full_chroma_int,format=rgb24",
                              "-f", "rawvideo", "-"], capture_output=True, check=True).stdout
        size = W * H * 3
        lum = np.array([luminance_cells(thumb(raw[k * size:(k + 1) * size], W, H)) for k in range(len(raw) // size)])
        assert P._decodes_as_rendered(out, lum, 30, W, H) is None
        neg = Path(d) / "negative.mp4"
        subprocess.run(["ffmpeg", "-v", "error", "-i", str(out), "-vf", "negate", "-c:a", "copy", str(neg)], check=True)
        assert P._decodes_as_rendered(neg, lum, 30, W, H), "a negative passed the check"

        # A card's encoder that will not start: the song is made on the CPU, and the note says so.
        keep = E.gpu_encoder
        E.gpu_encoder = lambda: ("Test", "h264_amf" if gpu is None else gpu[1], ("-rc", "no_such_mode"))
        try:
            again = Path(d) / "again.mp4"
            stats = P.render_song(song, again, c, f, look)
        finally:
            E.gpu_encoder = keep
        assert stats["encoder"] == E.describe(None, c["video"]["crf"], 18) and "CPU" in stats.get("encoder_note", ""), stats
        assert again.exists() and abs(int(_probe(again, "v:0", "nb_frames")["nb_frames"]) - f.n) <= 1


# ------------------------------------------------------------------------------ 7. a/v sync

def test_sync():
    """The _sync scene is white in proportion to u_kick. The synthetic song has a kick every
    0.5 s, so every 15th frame must be the brightest of its neighbourhood, in the encoded file."""
    P, L = importlib.import_module("stviz.pipeline"), importlib.import_module("stviz.looks")
    c = cfg()
    c["title"]["show"] = "off"
    with tempfile.TemporaryDirectory() as d:
        song, out = Path(d) / "sync.wav", Path(d) / "sync.mp4"
        _wav(song, A.synth_song())
        P.render_song(song, out, c, P.prepare(song, c), L.Look(main="_sync", drop=None, palette="mono", seed=0.5))
        raw = subprocess.run(["ffmpeg", "-v", "error", "-i", str(out), "-vf", "scale=16:9", "-pix_fmt", "gray",
                              "-f", "rawvideo", "-"], capture_output=True, check=True).stdout
        y = np.frombuffer(raw, np.uint8).reshape(-1, 16 * 9).mean(1)
        for k in np.arange(5.0, 15.0, 0.5):
            j = int(round(k * 30))
            peak = j - 5 + int(np.argmax(y[j - 5:j + 6]))
            assert abs(peak - j) <= 1, f"flash for the kick at {k:.1f} s is on frame {peak}, expected {j}"


def main():
    tests = [("1 analysis", A.selftest), ("2 scenes", test_scenes), ("2b badge motion", test_badge_motion), ("3 looks", test_looks),
             ("4 title card", test_overlay), ("4b cover", test_cover), ("5 selection", test_selection), ("5c timing", test_timing), ("5c2 drop score", test_scorer), ("5c3 approval", test_approval), ("5c4 kick weights", test_kick_weights), ("5d beat", test_beats), ("5e returns", test_returns), ("5f lifts", test_lifts),
             ("5b channel look", test_channel_look), ("5g a look's clock", test_clock), ("5h particles", test_particles), ("5j voltage", test_voltage), ("5k growth", test_growth), ("5l wingbeat", test_wingbeat), ("5i cover fit", test_cover_fit),
             ("6 pipeline", test_pipeline), ("6b GPU encoding", test_gpu_encoding),
             ("7 a/v sync", test_sync)]
    bad = 0
    for name, fn in tests:
        try:
            fn()
            print(f"PASS  {name}")
        except ModuleNotFoundError as e:
            if not (e.name or "").startswith("stviz"):
                raise
            bad += 1
            print(f"TODO  {name}: {e.name} is not written yet")
        except Exception as e:
            bad += 1
            print(f"FAIL  {name}: {type(e).__name__}: {e}")
            traceback.print_exc()
    print("ALL PASSED" if not bad else f"{bad} of {len(tests)} not passing")
    sys.exit(1 if bad else 0)


if __name__ == "__main__":
    main()
