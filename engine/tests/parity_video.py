"""Compare the two engines' pictures, picture lane and videos, asked for as the app asks: JSON to a child process.

Each engine runs on its own temporary copy of the project, with synthetic songs. Needs ffmpeg and a graphics card with
OpenGL 3.3. Parts: flashes, stills, lane, videos, card. --only NAME runs one. --keep DIR saves the pictures that differ most.
"""
import argparse
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import time
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import numpy as np
from PIL import Image

from parity_cover import barred_badge, synthetic_cover
from parity_frames import CHANGED, LRC, OVER, song
from parity_phase2 import REPO, analyze as A, write_song
from stviz import preview

BIN = REPO / "engine/target/debug"
ENGINE = [os.environ.get("WAVEFORM_ENGINE") or BIN / "waveform-engine.exe", "--engine"]     # WAVEFORM_ENGINE: WaveForm.exe, which answers the same
TITLE, SECOND, STROBE = "Night Drive", "Second Song", "Strobe"
SHOWS = "scale=in_color_matrix=bt709:in_range=tv:flags=accurate_rnd+full_chroma_int,format=rgb24"
QUALITY = """
[quality.test]
width = 640
height = 360
fps = 30
samples = 2
gpu_qp = 18
gpu_size = 3.0
"""
keep = None


def ffmpeg(*args) -> bytes:
    return subprocess.run(["ffmpeg", "-v", "error", "-y", *map(str, args)], capture_output=True, check=True).stdout


def make_songs(folder: Path) -> None:
    folder.mkdir()
    write_song(folder / f"{TITLE}.wav", song())
    synthetic_cover().save(folder / "cover.png")
    # With a cover, AAC sound that a video takes as it is, and timed lyrics in its tags.
    ffmpeg("-ss", 5, "-t", 9, "-i", folder / f"{TITLE}.wav", "-i", folder / "cover.png", "-map", "0:a", "-map", "1:v", "-c:a", "aac", "-b:a", "192k",
           "-c:v", "mjpeg", "-q:v", 2, "-disposition:v", "attached_pic", "-metadata", "lyrics=[00:02.00]In the tags\n[00:05.00]Two lines\n", folder / f"{SECOND}.m4a")
    (folder / "cover.png").unlink()
    (folder / "Broken.wav").write_bytes(b"not a song")
    # Kicks five times a second, for the flash check.
    sr = A.SR
    x, t = np.random.default_rng(3).normal(0, 0.0005, (8 * sr, 2)), np.arange(int(sr * 0.15)) / sr
    for k in np.arange(1, 7, 0.2):
        j = int(k * sr)
        x[j:j + len(t)] += (0.8 * np.sin(2 * np.pi * (52 * t + 3 * (1 - np.exp(-t / 0.03)))) * np.exp(-t / 0.05))[:, None]
    write_song(folder / f"{STROBE}.wav", x)


def make_root(root: Path, songs: Path) -> Path:
    """A copy of the project with two more looks: one that reads its own past and one that flashes with every kick. Its videos
    lose nothing to compression, so what differs in them was drawn differently."""
    for d in ("stviz", "shaders", "assets"):
        shutil.copytree(REPO / d, root / d, ignore=shutil.ignore_patterns("__pycache__"))
    shutil.copy2(REPO / "palettes.json", root)
    text = (REPO / "config.toml").read_text(encoding="utf-8")
    for key, value in {"songs_dir": f"'{songs}'", "drop_scene_chance": "1.0", "drop_scene_share": "0.6", "crf": "0", "preset": '"ultrafast"'}.items():
        text, n = re.subn(rf"^{key}\s*=.*$", lambda _: f"{key} = {value}", text, count=1, flags=re.M)
        assert n == 1, key
    (root / "config.toml").write_text(text + QUALITY, encoding="utf-8")
    scenes = root / "shaders/scenes"
    shutil.copy2(scenes / "_smoke.glsl", scenes / "smoke.glsl")
    sync = (scenes / "_sync.glsl").read_text(encoding="utf-8")
    (scenes / "strobe.glsl").write_text(sync.replace('"roles": []', '"roles": ["pick"]').replace("Sync test", "Strobe"), encoding="utf-8")
    barred_badge().save(root / "badge.png")
    (root / "lyrics").mkdir()
    (root / f"lyrics/{TITLE}.lrc").write_text(LRC, encoding="utf-8")
    return root


def ask(engine: str, root: Path, cmd: str, text: str) -> tuple[int, list[dict], str]:
    exe = [sys.executable, "-m", "stviz.api"] if engine == "py" else [*ENGINE, "--root", root]
    r = subprocess.run([*exe, cmd], input=text.encode(), capture_output=True, cwd=root, env=dict(os.environ, PYTHONPATH=str(root)))
    return r.returncode, [json.loads(line) for line in r.stdout.decode().splitlines()], r.stderr.decode("utf-8", "replace")


def both(roots: dict, cmd: str, req: dict) -> dict:
    """The same request to both engines at once. "ROOT" in it becomes each one's own folder."""
    def one(engine):
        text = json.dumps(req).replace("ROOT", roots[engine].as_posix())
        return ask(engine, roots[engine], cmd, text)
    with ThreadPoolExecutor(2) as pool:
        return dict(zip(roots, pool.map(one, roots)))


def far(a: np.ndarray, b: np.ndarray) -> tuple[float, float, int]:
    """The share of the pixels that differ at all, the share that does by over 2 of 255, and the largest difference."""
    gap = np.abs(a.astype(np.int16) - b).max(-1)
    return float((gap > 0).mean()), float((gap > 2).mean()), int(gap.max())


# ---------------------------------------------------------------------------------------------------------- flashes

def flashes(tmp: Path) -> str:
    """The flash measure, on grids that swing at random, on exact ties at a quarter of the picture and on pictures."""
    rng = np.random.default_rng(5)
    grids, todo = [], []
    for k in range(60):
        n, fps = int(rng.integers(1, 400)), int(rng.choice([24, 25, 30, 50, 60]))
        if k % 3 == 0:                                        # whole blocks of cells switch, 36 (a quarter) among them
            level = np.zeros((n, 144), np.float32)
            for size in (12, 12, 12, 13)[:3 + k % 2]:
                cells, period = rng.choice(144, size, replace=False), int(rng.integers(2, 20))
                level[:, cells] = np.where(np.arange(n)[:, None] // period % 2, rng.choice([19.9, 20.0, 90.0]), 0)
        elif k % 3 == 1:
            level = np.cumsum(rng.normal(0, 9, (n, 1)) + rng.normal(0, 3, (n, 144)), 0)
        else:                                                 # up to and over the ceiling
            level = 150 + 60 * np.sin(np.arange(n)[:, None] * rng.uniform(0.1, 2)) * rng.uniform(0, 1, 144)
        grids.append(np.clip(level, 0, 200).astype(np.float32))
        path = tmp / f"grid{k}.raw"
        path.write_bytes(grids[-1].tobytes())
        todo.append(dict(light=str(path), fps=fps))
    sizes = [(320, 180), (333, 187), (1280, 720)]
    for w, h in sizes:
        pictures = rng.integers(0, 256, (3, h // 9 + 1, w // 9 + 1, 3), np.uint8).repeat(9, 1).repeat(9, 2)[:, :h, :w]
        path = tmp / f"pictures{w}.raw"
        path.write_bytes(pictures.tobytes())
        grids.append(np.stack([preview.luminance_cells(preview.thumb(p.tobytes(), w, h)) for p in pictures]))
        todo.append(dict(frames=str(path), size=[w, h], fps=30))
    out = subprocess.run([BIN / "examples/flash.exe"], input="".join(json.dumps(c) + "\n" for c in todo), capture_output=True, text=True, check=True).stdout
    most = 0.0
    for case, grid, line in zip(todo, grids, out.splitlines(), strict=True):
        got, want = json.loads(line), preview.flash_rate(grid, case["fps"])
        np.testing.assert_allclose(got["light"], grid, rtol=1e-6, atol=1e-5)
        np.testing.assert_array_equal(got["rate"], want)
        most = max(most, float(want.max()))
    return f"{len(todo)} runs, up to {most:g} flashes a second"


# ----------------------------------------------------------------------------------------------------------- stills

def still_cases() -> list[tuple[str, dict, dict]]:
    """(name, user.json, the request). Every look is drawn in parity_frames.py: here it is what a request can ask."""
    def items(*pairs, **more):
        return [dict(look=look, at=at, out=f"ROOT/out/{k}.png", **more) for k, (look, at) in enumerate(pairs)]
    own = {"hue": 40.0, "vivid": 1.3, "react": {"camera": 0.0, "flash": 2.0}, "fit": 0.6, "vignette": 0.4, "brightness": 1.3}
    base = dict(song=TITLE, width=640, height=360)
    return [
        ("moments", {}, dict(base, items=items(("default", "calm"), ("emblem", "groove"), ("ocean", "drop"), ("clouds", "calm"), ("saturn", 12.55),
                                               ("default_v3", "9.1"), ("strobe", 0), ("strobe", 999), ("bokeh", "groove")))),
        ("a look that reads its own past", {}, dict(base, items=items(("smoke", "drop"), ("smoke", 0.5), ("ocean", 2)))),
        ("drops by ear", {"drops": {TITLE: ["6.500 soft", 17.0]}}, dict(base, items=items(("aurora", "drop"), ("default_v4", "calm"), ("strobe", 17)))),
        ("no drops", {"timing": {"drops": False}}, dict(base, items=items(("aurora", "drop"), ("default_v4", "groove")))),
        ("saved colors", {"colors": {TITLE: own}, "look": {"cover_recolor": True, "lyrics_style": "cinema"}},
         dict(base, items=items(("default_v4", "drop"), ("eclipse", "drop")) + [
             dict(look="eclipse", at="drop", out="ROOT/out/8.png", colors=None),
             dict(look="default_v3", at="drop", out="ROOT/out/9.png", colors={"from": "ember", "badge": "ROOT/badge.png", "equalizer": True})])),
        ("own badge and rings", {"look": {"badge": "ROOT/badge.png", "badge_recolor": False, "rings": {"ocean": "spikes", "aurora": "nothing"}, "lyrics_room": False},
                                 "react": {"camera": 0.3}},
         dict(base, items=items(("default_v4", "drop"), ("ocean", "drop"), ("aurora", "drop")))),
        ("no rings, no lyrics", {"look": {"circle": False, "emblem_colors": "emblem"}, "lyrics_off": [TITLE]},
         dict(base, items=items(("default_v4", "drop"), ("ocean", "drop")))),
        ("asked in the request", {"look": {"circle": False}}, dict(song=TITLE, width=333, height=187, samples=1, seed=0.8, palette="ember", ring="dots",
                                                                   items=items(("default_v4", "drop"), ("ocean", "drop")))),
        ("a look for the drops", {"look": {"rings": {"clouds": "wave"}}}, dict(base, items=[
            dict(look="ocean", drop_look="voltage", at="drop", out="ROOT/out/0.png"), dict(look="ocean", drop_look="ocean", at=15.6, out="ROOT/out/1.png"),
            dict(look="ocean", drop_look="default_v4", at=15.6, out="ROOT/out/2.png"), dict(look="default_v4", drop_look="clouds", at=17.2, out="ROOT/out/3.png"),
            dict(look="smoke", drop_look="clouds", at=15.5, drop_ring="spikes", out="ROOT/out/4.png"), dict(look="voltage", drop_look="smoke", at=9, out="ROOT/out/5.png"),
            dict(look="clouds", ring="dots", drop_look="Gargantua", drop_ring="none", at="calm", out="ROOT/out/6.png", colors=own)])),
        ("a look for the drops, no rings", {"look": {"circle": False}}, dict(base, items=[
            dict(look="ocean", drop_look="clouds", at="drop", out="ROOT/out/0.png"), dict(look="ocean", drop_look="clouds", drop_ring="wave", at="drop", out="ROOT/out/1.png")])),
        ("one picture of a song with a cover", {}, dict(song=f"ROOT/../songs/{SECOND}.m4a", look="clouds", at=4, ring="none", out="ROOT/out/0.png")),
        ("what fails", {}, dict(base, items=[dict(look="no_such", at="drop", out="ROOT/out/0.png"), dict(look="ocean", at="soon", out="ROOT/out/1.png"),
                                             dict(look="ocean", at="drop", out="ROOT/out/2.png", colors={"hue": 400}),
                                             dict(look="ocean", drop_look="no_such", at="drop", out="ROOT/out/4.png"),
                                             dict(look="ocean", at="drop", out="ROOT/out/3.jpg")])),
    ]


def same_answers(name: str, said: dict, roots: dict) -> list[dict]:
    """Both engines' answers are the same but for their folders and the words of a failure."""
    def plain(engine):
        lines = json.loads(json.dumps(said[engine][1]).replace(json.dumps(str(roots[engine]))[1:-1], "ROOT").replace(roots[engine].as_posix(), "ROOT"))
        return [{k: bool(v) if k == "message" else v for k, v in line.items()} for line in lines]
    got, want = plain("rs"), plain("py")
    assert said["rs"][0] == said["py"][0] and got == want, (name, said["rs"][0], got, said["py"][0], want, said["rs"][2][-600:])
    return want


def stills(tmp: Path) -> str:
    make_songs(tmp / "songs")
    cases = still_cases()

    def group(k: int) -> list[str]:
        """Every third case, on a pair of copies of its own: the settings are files in them."""
        roots = {e: make_root(tmp / f"{e}{k}", tmp / "songs") for e in ("py", "rs")}
        out = []
        for name, user, req in cases[k::3]:
            for root in roots.values():
                shutil.rmtree(root / "out", ignore_errors=True)
                (root / "user.json").write_text(json.dumps(user).replace("ROOT", root.as_posix()), encoding="utf-8")
            said = same_answers(name, both(roots, "still", req), roots)
            assert len(said) == len(req.get("items", [1])), (name, said)
            made = [Path(line["path"]).name for line in said if line.get("path")]
            assert name == "what fails" or len(made) == len(said), (name, said)
            worst = (0.0, 0.0, 0)
            for file in made:
                pair = [np.asarray(Image.open(roots[e] / "out" / file).convert("RGB")) for e in ("py", "rs")]
                assert pair[0].shape == pair[1].shape == (req.get("height", 540), req.get("width", 960), 3), (name, file, pair[0].shape, pair[1].shape)
                if file.endswith(".jpg"):                     # two JPEG encoders: close, and about as large
                    sizes = [(roots[e] / "out" / file).stat().st_size for e in ("py", "rs")]
                    rms = float(np.sqrt(np.mean((pair[0].astype(float) - pair[1]) ** 2)))
                    assert rms < 1.5 and abs(sizes[1] / sizes[0] - 1) < 0.1, (name, rms, sizes)
                    out.append(f"{name}, {file}: rms {rms:.2f} of 255, {sizes[1]} bytes against {sizes[0]}")
                    continue
                gap = far(*pair)
                worst = max(worst, gap)
                if keep:
                    Image.fromarray(np.concatenate(pair, 1)).save(keep / f"{name.replace(' ', '_').replace(',', '')}_{file}")
                assert gap[0] <= CHANGED and gap[1] <= OVER, (name, file, gap)
            out.append(f"{name}: {len(made)} pictures, {100 * worst[0]:.3f} % changed, {100 * worst[1]:.4f} % over 2, max {worst[2]}")
        return out
    with ThreadPoolExecutor(3) as pool:
        lines = [line for part in pool.map(group, range(3)) for line in part]
    return "\n    ".join([f"{len(cases)} requests", *lines])


# ------------------------------------------------------------------------------------------------------------- lane

def lane(tmp: Path) -> str:
    """One process for many requests draws what a new process would, whatever changed between two of them."""
    make_songs(tmp / "songs")
    root, other = (make_root(tmp / n, tmp / "songs") for n in ("lane", "alone"))
    p = subprocess.Popen([*ENGINE, "--root", root, "stills"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE, cwd=root)
    try:
        return ask_lane(p, tmp, root, other)
    finally:                                                  # it holds files in the folders that are deleted next
        p.kill()
        p.wait()


def ask_lane(p: subprocess.Popen, tmp: Path, root: Path, other: Path) -> str:
    def answers():
        lines = []
        while not lines or lines[-1].get("event") != "batch":
            line = p.stdout.readline()
            assert line, p.stderr.read().decode("utf-8", "replace")[-800:]
            lines.append(json.loads(line))
        return lines[:-1]

    def change(path: str, text: str):
        for r in (root, other):
            (r / path).write_text(text, encoding="utf-8")

    def request(at="drop", song=TITLE, size=(320, 180), looks=("ocean", "default_v4", "smoke", "voltage")):
        return dict(song=song, width=size[0], height=size[1], items=[dict(look=x, at=at, out=f"ROOT/out/{x}.png") for x in looks])

    def check(name: str, req: dict, send=lambda line: line, moved=None):
        """Ask the lane and a process of its own. moved: whether the pictures differ from the ones before."""
        old = {f.name: f.read_bytes() for f in (root / "out").glob("*.png")}
        with ThreadPoolExecutor(1) as pool:
            job = pool.submit(ask, "rs", other, "still", json.dumps(req).replace("ROOT", other.as_posix()))
            p.stdin.write(send((json.dumps(req).replace("ROOT", root.as_posix()) + "\n").encode()))
            p.stdin.flush()
            said = answers()
            code, alone, err = job.result()
        assert code == 0 and [x["path"] and Path(x["path"]).name for x in said] == [x["path"] and Path(x["path"]).name for x in alone], (name, said, alone, err[-400:])
        for x in said:
            file = Path(x["path"]).name
            new = (root / "out" / file).read_bytes()
            assert new == (other / "out" / file).read_bytes(), f"{name}: {file} is not what a new process draws"
            assert moved is None or (new != old[file]) == moved, f"{name}: {file} {'did not change' if moved else 'changed'}"
        done.append(name)

    def fails(name: str, line: bytes, words: str):
        p.stdin.write(line)
        p.stdin.flush()
        said = answers()
        assert len(said) == 1 and said[0]["event"] == "error" and words in said[0]["message"], (name, said)
        done.append(name)

    done = []
    check("the first request, before the lane is ready", request())
    time.sleep(1.5)                                          # the lane compiles scenes meanwhile
    check("the same again", request(), moved=False)
    def halves(line):
        p.stdin.write(line[:40])
        p.stdin.flush()
        time.sleep(0.3)
        return line[40:]
    check("a request in two halves", request(at=12.55), send=halves, moved=True)
    fails("not JSON", b"not json\n", "not JSON")
    fails("not a request", b"[1]\n", "JSON object")
    fails("no such song", json.dumps(request(song="Nothing")).encode() + b"\n", "Nothing")
    fails("no song named", b'{"items": [{"look": "ocean"}]}\n', "'song'")
    check("after the failures", request(), moved=True)
    change("user.json", json.dumps({"drops": {TITLE: [17.0]}}))
    check("another drop list", request(), moved=True)
    change("user.json", json.dumps({"look": {"cover_recolor": True, "badge_recolor": False}, "react": {"camera": 0.1}, "colors": {TITLE: {"hue": 90}}}))
    check("other settings", request(), moved=True)
    change("user.json", "{}")
    check("the settings of before", request(), moved=True)
    check("another song", request(song=SECOND, at=4), moved=True)
    check("a larger picture", request(size=(480, 270)), moved=True)
    check("back to the first", request(), moved=True)
    ocean = (root / "shaders/scenes/ocean.glsl").read_text(encoding="utf-8")
    change("shaders/scenes/ocean.glsl", re.sub(r"\bu_seed\b", "(u_seed + 0.31)", ocean))
    check("an edited shader", request(looks=["ocean"]), moved=True)
    change("shaders/scenes/ocean.glsl", ocean + "\nbroken\n")
    p.stdin.write((json.dumps(request(looks=["ocean", "smoke"])).replace("ROOT", root.as_posix()) + "\n").encode())
    p.stdin.flush()
    said = answers()
    assert said[0]["path"] is None and "ocean" in said[0]["message"] and said[1]["path"], said
    change("shaders/scenes/ocean.glsl", ocean)
    write_song(tmp / f"songs/{TITLE}.wav", song()[:, ::-1] * 0.9)
    check("another master of the song", request(at=9.1), moved=True)
    out, _ = p.communicate((json.dumps(request(looks=["ocean"])).replace("ROOT", root.as_posix())).encode())     # the last line, without its end
    assert [json.loads(x).get("event") or "picture" for x in out.splitlines()] == ["picture", "batch"] and p.returncode == 0, (out, p.returncode)
    return f"{len(done) + 2} requests to one process"


# ----------------------------------------------------------------------------------------------------------- videos

def look_at(video: Path) -> tuple[dict, np.ndarray, bytes]:
    """What a video is, its frames as RGB and its sound as it is stored."""
    probe = subprocess.run(["ffprobe", "-v", "error", "-show_entries", "stream=codec_name,profile,width,height,pix_fmt,nb_frames,r_frame_rate,color_range,"
                            "color_space,color_transfer,color_primaries,has_b_frames,sample_rate,channels,duration", "-of", "json", video], capture_output=True, check=True)
    streams = json.loads(probe.stdout)["streams"]
    w, h = streams[0]["width"], streams[0]["height"]
    return streams, np.frombuffer(ffmpeg("-i", video, "-vf", SHOWS, "-f", "rawvideo", "-"), np.uint8).reshape(-1, h, w, 3), ffmpeg("-i", video, "-map", "0:a", "-c", "copy", "-f", "md5", "-")


def same_events(name: str, said: dict, roots: dict) -> list[dict]:
    """Both engines tell the app the same, apart from how fast they were."""
    def plain(engine):
        out = []
        for line in json.loads(json.dumps(said[engine][1]).replace(json.dumps(str(roots[engine]))[1:-1], "ROOT")):
            kind = line.get("event")
            if kind == "progress":
                assert set(line) == {"event", "index", "frame", "frames", "fps", "eta_s"} and line["fps"] > 0, line
                if line["frame"] < line["frames"]:
                    continue
                assert line["eta_s"] == 0, line
            loose = {"plan": ("free_bytes",), "progress": ("fps",), "done": ("seconds", "mb"), "end": ("seconds",)}.get(kind, ())
            assert all(line[k] >= 0 for k in loose), line
            out.append({k: v for k, v in line.items() if k not in loose})
        return out
    got, want = plain("rs"), plain("py")
    for g, w in zip(got, want):
        assert g == w and list(g) == list(w), (name, g, w, said["rs"][2][-800:])
    assert len(got) == len(want) and said["rs"][0] == said["py"][0], (name, got, want, said["rs"][2][-800:])
    return want


def videos(tmp: Path) -> str:
    make_songs(tmp / "songs")
    roots = {e: make_root(tmp / e, tmp / "songs") for e in ("py", "rs")}
    # The looks the songs have already: two scenes by luck; a Default look with another asked for on its drops, and colors
    # asked for with them; one that flashes. "Broken" has none.
    look = lambda main, drop=None, ring="circle_bars", mood=None: dict(main=main, drop=drop, palette="cover", seed=0.42, circle=ring, mood=mood)
    book = {TITLE: look("aurora", "clouds"), STROBE: look("strobe", ring="circle_none"),
            SECOND: dict(look("default_v4", "clouds", "circle_none", [0.7, 0.4]), drop_circle="circle_wave", appearance={"hue": 40.0, "react": {"camera": 0.5}})}
    book = {t: book[t] for t in (TITLE, SECOND, STROBE)}
    for root in roots.values():
        (root / "looks.json").write_text(json.dumps(book), encoding="utf-8")
        # One drop of 22 s: its scene shows for 15 of them, 60 % of the song.
        (root / "user.json").write_text(json.dumps({"drops": {TITLE: [2.0]}}), encoding="utf-8")
        (root / "output").mkdir()
        (root / f"output/{TITLE}.part.mp4").write_bytes(b"left by a render that was stopped")
    out = []

    events = same_events("all", both(roots, "render", dict(quality="test", settings={"timing": {"fade_out": 2.5}})), roots)
    kinds = [e["event"] for e in events]
    assert events[0]["songs"] == ["Broken", TITLE, SECOND, STROBE] and events[-1]["rendered"] == 3 and events[-1]["failed"] == 1, events[-1]
    assert kinds[:4] == ["plan", "song", "failed", "song"] and events[-1]["checks"] == 1 and "Broken.wav" in events[2]["message"], (kinds, events[-1])
    for title in book:
        pair = {e: look_at(roots[e] / f"output/{title}.mp4") for e in roots}
        (what, a, sound), (what2, b, sound2) = pair["py"], pair["rs"]
        assert what == what2 and sound == sound2 and a.shape == b.shape, (title, what, what2, sound, sound2, a.shape, b.shape)
        rms = np.sqrt(((a.astype(np.float32) - b) ** 2).reshape(len(a), -1).mean(1))
        late = np.sqrt(((a[1:].astype(np.float32) - b[:-1]) ** 2).mean())
        sides = {e: json.loads((roots[e] / f"output/{title}.look.json").read_text(encoding="utf-8")) for e in roots}
        numbers = {k: (sides["py"].pop(k), sides["rs"].pop(k)) for k in ("flash", "flash_over_s", "duration")}
        assert sides["py"] == sides["rs"] and all(x == y for x, y in numbers.values()), (title, sides, numbers)
        if keep:
            k = int(rms.argmax())
            Image.fromarray(np.concatenate([a[k], b[k]], 1)).save(keep / f"video_{title.replace(' ', '_')}_{k}.png")
        out.append(f"{title}: {len(a)} frames, rms {rms.mean():.2f} of 255 and {rms.max():.2f} in the worst (one frame late: {late:.1f}), "
                   f"up to {numbers['flash'][0]:g} flashes a second, over 3 for {numbers['flash_over_s'][0]:.1f} s")
        assert rms.max() < 0.5 and rms.mean() < 0.1 and late > 3, out[-1]
    texts = [(roots[e] / f"lyrics/{SECOND}.lrc").read_text(encoding="utf-8") for e in roots]
    assert texts[0] == texts[1] and "In the tags" in texts[0], texts
    for e, root in roots.items():
        files = sorted(f.name for f in (root / "output").iterdir())
        assert files == ["Night Drive.look.json", "Night Drive.mp4", "Second Song.look.json", "Second Song.mp4", "Strobe.look.json", "Strobe.mp4", "_errors.log"], (e, files)
        assert re.match(r"\d{4}-\d\d-\d\d \d\d:\d\d:\d\d  Broken\.wav\n", (root / "output/_errors.log").read_text(encoding="utf-8")), e
    assert json.loads((roots["py"] / "looks.json").read_text()) == json.loads((roots["rs"] / "looks.json").read_text())

    # Made again as it was: a new file beside the first one, the very same video.
    events = same_events("keep", both(roots, "render", dict(songs=[SECOND.upper()], redo="keep", quality="test", settings={"timing": {"fade_out": 2.5}})), roots)
    again = roots["rs"] / f"output/{SECOND} (Glasswing).mp4"
    assert events[-1]["rendered"] == 1 and again.read_bytes() == (roots["rs"] / f"output/{SECOND}.mp4").read_bytes()
    # Nothing to do, then what a job may not ask.
    done = same_events("done", both(roots, "render", dict(songs=[TITLE], quality="test")), roots)
    assert [e["event"] for e in done] == ["end"] and done[0]["skipped"] == 1, done
    wrong = [dict(songs=["Nope", TITLE, "Nor this"]), dict(songs=5), dict(songs=[1]), dict(redo="again"), dict(look="ocean", redo="keep"), dict(look="no_such"),
             dict(drop_look="ocean"), dict(look="random", colors={"hue": 40}), dict(look="ocean", drop_look="no_such"), dict(look="ocean", colors={"hue": 400}),
             dict(look="ocean", drop_look="clouds", redo="keep"), dict(look="ocean", colors="red"),
             dict(quality="best"), dict(settings={"songs_dir": str(tmp / "nowhere")}), dict(settings={"timing": {"fade_in": 99}}),
             dict(settings={"songs_dir": str(tmp / "songs"), "output_dir": str(tmp / "songs/videos")})]
    with ThreadPoolExecutor(4) as pool:
        for job, said in zip(wrong, pool.map(lambda job: both(roots, "render", job), wrong)):
            same_events(str(job), said, roots)
            assert said["rs"][0] in (1, 2) and said["rs"][1][0]["event"] == "error", said
    # A new look: luck picks its seed, so only what does not depend on it is compared.
    said = both(roots, "render", dict(songs=[SECOND], look="default_v3", drop_look="clouds", colors={"vivid": 1.2}, quality="test"))
    for e, (code, lines, err) in said.items():
        got = next(x for x in lines if x["event"] == "look")
        assert code == 0 and got["look"]["main"] == "default_v3" and Path(got["out"]).name == f"{SECOND} (Default v3).mp4" and Path(got["out"]).is_file(), (e, lines, err[-600:])
        assert json.loads((roots[e] / "looks.json").read_text())[SECOND] == got["look"], e
        assert got["look"]["drop"] == "clouds" and got["look"]["drop_circle"].startswith("circle_") and got["look"]["appearance"] == {"vivid": 1.2}, got
    a, b = (next(x for x in said[e][1] if x["event"] == "look") for e in roots)
    assert a["look"]["mood"] == b["look"]["mood"] and a["look"]["palette"] == b["look"]["palette"] and a["drops"] == b["drops"], (a, b)
    return "\n    ".join([f"{4 + len(wrong)} jobs", *out])


def card(tmp: Path) -> str:
    """A video encoded on the graphics card, where one here can."""
    make_songs(tmp / "songs")
    (tmp / "songs/Broken.wav").unlink()
    roots = {e: make_root(tmp / e, tmp / "songs") for e in ("py", "rs")}
    for root in roots.values():
        look = dict(main="aurora", drop=None, palette="cover", seed=0.42, circle="circle_bars", mood=None)
        (root / "looks.json").write_text(json.dumps({STROBE: look}), encoding="utf-8")
    said = both(roots, "render", dict(songs=[STROBE], quality="test", settings={"video": {"encoder": "gpu"}}))
    events = same_events("card", said, roots)
    done = next(e for e in events if e["event"] == "done")
    (what, a, _), (what2, b, _) = (look_at(roots[e] / f"output/{STROBE}.mp4") for e in roots)
    rms = float(np.sqrt(((a.astype(np.float32) - b) ** 2).mean()))
    assert what == what2 and a.shape == b.shape and rms < 1.5, (what, what2, rms)
    checked = [e for e in roots if "video check: the decoded frames are within" in said[e][2]]
    assert len(checked) == (2 if "graphics card" in done["encoder"] else 0), said
    return f"{done['encoder']}, rms {rms:.2f} of 255"


PARTS = (flashes, stills, lane, videos, card)


def run(part) -> tuple[str, float]:
    started = time.perf_counter()
    with tempfile.TemporaryDirectory(prefix="wf-video-") as td:
        return part(Path(td).resolve()), time.perf_counter() - started


def main() -> None:
    global keep
    args = argparse.ArgumentParser(description=__doc__)
    args.add_argument("--keep", type=Path)
    args.add_argument("--only", choices=[p.__name__ for p in PARTS])
    args = args.parse_args()
    keep = args.keep
    if keep:
        keep.mkdir(parents=True, exist_ok=True)
    todo = [p for p in PARTS if args.only in (None, p.__name__)]
    with ThreadPoolExecutor(len(todo)) as pool:
        for part, job in [(p, pool.submit(run, p)) for p in todo]:
            said, seconds = job.result()
            print(f"{part.__name__}: {said} ({seconds:.0f} s)", flush=True)
    print("VIDEO PARITY PASSED")


if __name__ == "__main__":
    main()
