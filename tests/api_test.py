"""The engine's JSON interface (stviz/api.py), driven the way the desktop app drives it: as a child process, JSON
over pipes. Renders one 26 s synthetic song at draft quality into a temp folder. It runs on a copy of the engine in a
temp folder, so this folder's user.json and looks.json are never touched, whatever the app does meanwhile. Its songs
folder is its own too (a synthetic song): the owner's songs move, and a test must not depend on where they are.

    python tests\api_test.py

WAVEFORM_ENGINE names a program to test in its place: WaveForm.exe, which is the Rust engine.
"""
import json, os, re, shutil, subprocess, sys, tempfile, time, wave
from pathlib import Path
import numpy as np
SRC = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(SRC))
from stviz import analyze as A                                    # noqa: E402
_copy = tempfile.TemporaryDirectory()
ROOT = Path(_copy.name) / "engine"
for name in ("stviz", "shaders", "assets"):
    shutil.copytree(SRC / name, ROOT / name, ignore=shutil.ignore_patterns("__pycache__"))
for name in ("config.toml", "palettes.json"):
    shutil.copy2(SRC / name, ROOT / name)
(ROOT / "songs").mkdir()
with wave.open(str(ROOT / "songs" / "Api Song.wav"), "wb") as w:           # 52 s of kicks with a drop at 20 s
    w.setnchannels(2); w.setsampwidth(2); w.setframerate(48000)
    w.writeframes((np.clip(A.synth_song(), -1, 1) * 32767).astype("<i2").tobytes())
toml = (ROOT / "config.toml").read_text(encoding="utf-8")
toml = re.sub(r"^songs_dir\s*=.*$", lambda m: f"songs_dir = '{ROOT / 'songs'}'", toml, count=1, flags=re.M)   # a literal string: no escapes
(ROOT / "config.toml").write_text(toml, encoding="utf-8")
PY = sys.executable
ENGINE = [os.environ["WAVEFORM_ENGINE"], "--engine"] if os.environ.get("WAVEFORM_ENGINE") else [PY, "-m", "stviz.api"]
env = dict(os.environ, PYTHONPATH=str(ROOT))
def call(cmd, req=None):
    r = subprocess.run([*ENGINE, cmd], input=None if req is None else json.dumps(req).encode(), capture_output=True, cwd=str(ROOT), env=env)
    lines = [json.loads(l) for l in r.stdout.decode("utf-8").splitlines() if l.strip()]
    return r.returncode, lines, r.stderr.decode("utf-8", "replace")
code, out, err = call("info")
i = out[0]
print("info: exit", code, "| api", i["api"], "| songs", len(i["songs"]), "| done", sum(s["done"] for s in i["songs"]), "| visuals", [(v["id"], v["kind"]) for v in i["visuals"]][:6], "...",
      "| quality", i["quality"], "| settings", i["settings"], "| problems", i["problems"])
assert code == 0 and len(out) == 1 and i["songs"] and not i["problems"], err
assert all(s["seconds"] > 0 for s in i["songs"]) and set(i["estimate"]) == set(i["qualities"]), i["estimate"]
# A logo with an equalizer printed round its name can play it, song by song (the Colors sheet): WaveForm's badge has none.
assert i["badge_has_equalizer"] is False, i["badge_has_equalizer"]
code, out, err = call("render", {"songs": ["No Such Song"]})
print("bad job: exit", code, out)
assert code == 2 and out[0]["event"] == "error"
code, out, err = call("settings", {"react": {"camera": 9}})
print("bad setting: exit", code, out)
assert code == 2
# Encoding on the graphics card (Settings: Encoding): what this PC has, the choice saved and checked, and the size
# estimate growing with it (config.toml gpu_size).
code, out, err = call("encoders")
print("encoders:", code, out)
assert code == 0 and "gpu" in out[0] and (out[0]["gpu"] is None or out[0]["gpu"]["maker"] in ("NVIDIA", "AMD", "Intel")), (out, err[-400:])
code, out, _ = call("settings", {"video": {"encoder": "fast"}})
assert code == 2 and out[0]["event"] == "error", out
code, out, _ = call("settings", {"video": {"encoder": "gpu"}})
assert code == 0 and out[0]["settings"]["video"]["encoder"] == "gpu", out
gpu_estimate = call("info")[1][0]["estimate"]
call("settings", {})
code, out, _ = call("info")
assert out[0]["settings"]["video"]["encoder"] == "cpu", out[0]["settings"]
assert all(gpu_estimate[q]["mb_per_s"] > e["mb_per_s"] for q, e in out[0]["estimate"].items()), (gpu_estimate, out[0]["estimate"])
with tempfile.TemporaryDirectory() as d:
    d = Path(d); (d / "songs").mkdir()
    pcm = (np.clip(A.synth_song()[: 48000 * 26], -1, 1) * 32767).astype("<i2")
    with wave.open(str(d / "songs" / "Api Test.wav"), "wb") as w:
        w.setnchannels(2); w.setsampwidth(2); w.setframerate(48000); w.writeframes(pcm.tobytes())
    job = {"songs": "all", "look": "default_v3", "quality": "draft",
           "settings": {"songs_dir": str(d / "songs"), "output_dir": str(d / "out"), "timing": {"drops": False}, "react": {"camera": 0.5}}}
    code, out, err = call("render", job)
    kinds = [e.get("event") for e in out]
    print("render: exit", code, "| events", [k for n, k in enumerate(kinds) if k != "progress" or n < 4], "| progress events", kinds.count("progress"))
    print("  plan:", out[0]); print("  look:", next(e for e in out if e.get("event") == "look"))
    print("  done:", next((e for e in out if e.get("event") == "done"), None)); print("  end:", out[-1])
    assert code == 0 and kinds[0] == "plan" and kinds[-1] == "end" and "done" in kinds and out[-1]["rendered"] == 1, err[-800:]
    assert next(e for e in out if e.get("event") == "look")["drops"] == [], "drops were found with drop finding off"
    assert (d / "out" / "Api Test.mp4").stat().st_size > 20000
    # Made again: the video there stays, and the new one goes beside it with its look in its name.
    first = (d / "out" / "Api Test.mp4").stat()
    code, out, err = call("render", job)
    made = [Path(e["path"]).name for e in out if e.get("event") == "done"]
    print("made again:", code, made, "| look event names", [Path(e.get("out", "")).name for e in out if e.get("event") == "look"])
    assert code == 0 and made == ["Api Test (Default v3).mp4"], (made, err[-800:])
    assert (d / "out" / "Api Test.mp4").stat().st_mtime_ns == first.st_mtime_ns, "the video there was written over"
    assert (d / "out" / "Api Test (Default v3).look.json").is_file() and (d / "out" / "Api Test.look.json").is_file()
    code, out, err = call("render", job)
    made = [Path(e["path"]).name for e in out if e.get("event") == "done"]
    assert code == 0 and made == ["Api Test (Default v3 2).mp4"], (made, err[-800:])   # and again: a number, never over one
    # A story: a look for each part of the song, kept with the video, and pictured part by part. A part or a look that does
    # not exist is refused, and so are parts without a look.
    shutil.rmtree(d / "out")
    parts = {"open": "clouds", "build": "nebula", "end": "clouds"}
    code, out, err = call("render", {**job, "look": "ocean", "drop_look": "voltage", "parts": parts, "settings": {**job["settings"], "timing": {"drops": True}}})
    told = next(e for e in out if e.get("event") == "look")
    print("story: exit", code, told["text"], told["look"])
    assert code == 0 and {p: r["look"] for p, r in told["look"]["parts"].items()} == parts and (d / "out" / "Api Test.mp4").is_file(), (out[-2:], err[-800:])
    for wrong in ({"parts": {"chorus": "clouds"}}, {"parts": {"open": "no_such_look"}}, {"look": "random", "parts": parts}):
        code, out, _ = call("render", {**job, "look": "ocean", **wrong})
        assert code == 2 and out[0]["event"] == "error", (wrong, out)
    # Two seconds of that video again: a new one beside it, in the same story, and only those seconds are drawn.
    again = {"songs": "all", "redo": "part", "part": [9, 11], "settings": {**job["settings"], "timing": {"drops": True}}}
    code, out, err = call("render", again)
    done, drawn = next((e for e in out if e.get("event") == "done"), None), max(e["frames"] for e in out if e.get("event") == "progress")
    print("a part again: exit", code, done, "|", drawn, "frames")
    assert code == 0 and Path(done["path"]).name != "Api Test.mp4" and drawn <= 30 * 7, (out[-2:], err[-800:])
    note = json.loads(Path(done["path"]).with_suffix(".look.json").read_text(encoding="utf-8"))
    assert len(note["redone"]) == 1 and {p: r["look"] for p, r in note["parts"].items()} == parts and note["main"] == "ocean", note
    for wrong, said in (({"part": [9]}, 2), ({"part": None}, 2), ({"look": "ocean"}, 2), ({"part": [11, 9]}, 1)):
        code, out, _ = call("render", {**again, **wrong})
        assert code == said and any(e.get("event") in ("error", "failed") for e in out), (wrong, code, out)
    items = [{"look": "ocean", "drop_look": "voltage", "parts": parts, "at": at, "out": str(d / "pic" / f"story_{at}.jpg")} for at in ("open", "verse", "drop", "last", "end")]
    code, out, err = call("still", {"song": str(d / "songs" / "Api Test.wav"), "width": 320, "height": 180, "items": items})
    assert code == 0 and all(o["path"] for o in out), (out, err[-800:])
    # The opening is drawn with its own look, not the verses' (the cover in its middle is scaled once for the whole story).
    items = [{"look": look, "at": "open", "out": str(d / "pic" / f"{look}_open.jpg")} for look in ("clouds", "ocean")]
    call("still", {"song": str(d / "songs" / "Api Test.wav"), "width": 320, "height": 180, "items": items})
    from PIL import Image
    story, clouds, ocean = (np.asarray(Image.open(d / "pic" / f"{name}_open.jpg").convert("RGB"), float) for name in ("story", "clouds", "ocean"))
    near, far = np.abs(story - clouds).mean(), np.abs(story - ocean).mean()
    assert near < 1 and far > 5 * max(near, 0.2), ("a story's opening is not its look", near, far)
    code, out, err = call("still", {"song": str(d / "songs" / "Api Test.wav"), "look": "default_v2", "at": 21, "width": 480, "height": 270, "out": str(d / "pic" / "v2.png")})
    print("still: exit", code, out)
    assert code == 0 and Path(out[0]["path"]).stat().st_size > 5000, err[-800:]
    items = [{"look": "emblem", "at": "calm", "out": str(d / "pic" / "a.jpg")}, {"look": "no_such_visual", "at": "drop", "out": str(d / "pic" / "b.jpg")},
             {"look": "default_v3", "at": "drop", "out": str(d / "pic" / "c.jpg")}]
    code, out, err = call("still", {"song": str(d / "songs" / "Api Test.wav"), "width": 320, "height": 180, "items": items})
    print("stills: exit", code, [(o["look"], o["at"], bool(o["path"])) for o in out])
    assert code == 0 and len(out) == 3 and out[0]["path"] and out[1]["path"] is None and out[2]["path"], err[-800:]
    # The app's picture lane: requests one a line to one process (stills), each closed by {"event": "batch"}; the same
    # pictures as still makes them, a request that fails says so and the next is answered; the end of stdin ends it.
    lane = [{"song": str(d / "songs" / "Api Test.wav"), "width": 320, "height": 180,
             "items": [{"look": "emblem", "at": "calm", "out": str(d / "pic" / "s1.jpg")}, {"look": "no_such_visual", "at": "drop", "out": str(d / "pic" / "s2.jpg")}]},
            {"song": str(d / "no such song.wav"), "items": [{"look": "emblem", "at": "drop", "out": str(d / "pic" / "s3.jpg")}]},
            {"song": str(d / "songs" / "Api Test.wav"), "width": 320, "height": 180, "items": [{"look": "default_v3", "at": "drop", "out": str(d / "pic" / "s4.jpg")}]}]
    r = subprocess.run([*ENGINE, "stills"], input=("\n".join(json.dumps(x) for x in lane) + "\nnot json\n").encode(),
                       capture_output=True, cwd=str(ROOT), env=env)
    out = [json.loads(l) for l in r.stdout.decode("utf-8").splitlines() if l.strip()]
    ends = [k for k, o in enumerate(out) if o.get("event") == "batch"]
    print("stills lane: exit", r.returncode, [o.get("event") or (o["look"], bool(o["path"])) for o in out])
    assert r.returncode == 0 and len(ends) == 4, (out, r.stderr.decode("utf-8", "replace")[-800:])
    assert [(o["look"], bool(o["path"])) for o in out[:ends[0]]] == [("emblem", True), ("no_such_visual", False)], out
    assert [o.get("event") for o in out[ends[0] + 1:ends[1]]] == ["error"] and [bool(o["path"]) for o in out[ends[1] + 1:ends[2]]] == [True], out
    assert [o.get("event") for o in out[ends[2] + 1:ends[3]]] == ["error"], out
    assert (d / "pic" / "s1.jpg").read_bytes() == (d / "pic" / "a.jpg").read_bytes(), "the lane drew another picture than still"
    assert (d / "pic" / "s4.jpg").read_bytes() == (d / "pic" / "c.jpg").read_bytes(), "the lane drew another picture than still"
    # The live preview (play): a look set up on a song that stands where it starts to play from, then what the song does. Every
    # answer names its turn, and a picture's bytes follow its line.
    with subprocess.Popen([*ENGINE, "play"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, cwd=str(ROOT), env=env) as p:
        def tell(**line):
            p.stdin.write((json.dumps(line) + "\n").encode())
            p.stdin.flush()
        def hear(event):
            while True:
                said = json.loads(p.stdout.readline())
                rgb = p.stdout.read(said["width"] * said["height"] * 3) if said["event"] == "frame" else b""
                if said["event"] == event:
                    return said, rgb
        look = {"song": str(ROOT / "songs" / "Api Song.wav"), "item": {"look": "emblem"}, "width": 320, "height": 180}
        tell(**look, turn=1, **{"from": "drop"})
        ready, (first, rgb) = hear("ready")[0], hear("frame")
        assert ready["turn"] == first["turn"] == 1 and abs(first["t"] - ready["at"]) < 0.02 and ready["moments"]["drop"] == ready["at"], (ready, first)
        assert ready["drops"] and ready["at"] < ready["drops"][0][0] < ready["seconds"] and len(rgb) == 320 * 180 * 3 and max(rgb) > 100, ready
        tell(turn=2, at=5.0, when=time.time(), playing=True)
        frames = [m for m, _ in (hear("frame") for _ in range(30)) if m["turn"] == 2]
        print("play: ready at", ready["at"], "of", ready["seconds"], "| frames", len(frames), "from", frames[0]["t"], "to", frames[-1]["t"])
        assert len(frames) > 20 and frames[0]["t"] >= 5.0 and all(a["t"] < b["t"] for a, b in zip(frames, frames[1:])), frames
        tell(**{**look, "item": {"look": "no_such_visual"}}, turn=3, at=5.0, when=time.time(), playing=True)
        assert hear("error")[0]["turn"] == 3
        p.stdin.close()
        assert p.wait(30) == 0, "the end of stdin ends it"
    # Songs added from anywhere (dropped on the app) are listed beside the songs folder's and only read; one in the
    # videos folder is left out (its video would be written over it); a songs folder that does not exist is then no
    # problem. In the copy's user.json, put back afterwards.
    shutil.copy2(d / "songs" / "Api Test.wav", d / "Elsewhere Song.wav")
    shutil.copy2(d / "songs" / "Api Test.wav", d / "out" / "In Videos.wav")
    code, out, err = call("settings", {"songs_dir": str(d / "no such folder"), "output_dir": str(d / "out"),
                                       "added_songs": [str(d / "Elsewhere Song.wav"), str(d / "out" / "In Videos.wav"), str(d / "gone.wav")]})
    assert code == 0, (out, err[-800:])
    code, out, err = call("info")
    added = [(s["title"], s["added"]) for s in out[0]["songs"]]
    print("added songs:", added, "| problems", out[0]["problems"])
    assert code == 0 and added == [("Elsewhere Song", True)] and not out[0]["problems"], (added, out[0]["problems"], err[-800:])
    code, out, _ = call("settings", {"added_songs": "not a list"})
    assert code == 2, out
    # Cleared in the app: no folder and no songs is an empty list, not a problem.
    code, out, err = call("settings", {"songs_dir": "", "added_songs": [], "output_dir": str(d / "out")})
    assert code == 0, (out, err[-800:])
    code, out, err = call("info")
    print("cleared:", out[0]["songs_dir"], len(out[0]["songs"]), out[0]["problems"])
    assert code == 0 and out[0]["songs_dir"] == "" and out[0]["songs"] == [] and not out[0]["problems"], (out, err[-800:])
    call("settings", {})
# The drop timeline, on the test's song; saving drops goes to the copy's user.json.
USER = ROOT / "user.json"
if True:
    title = i["songs"][0]["title"]
    code, out, err = call("timeline", {"song": title, "points": 400})
    tl = out[0]
    print("timeline:", code, tl["title"], tl["seconds"], len(tl["level"]), "hits", len(tl["hits"]), "found", tl["found"], "pinned", tl["pinned"], tl["source"])
    assert code == 0 and len(tl["level"]) == 400 and tl["hits"] and max(tl["level"]) == 1.0, err[-800:]
    # The finder's drops as the editor shows them, each with how sure it is; the same times the engine draws at every
    # quality (one analysis, at 60 Hz; docs/AUDIO_TIMING_PLAN.md); and the latest moment a drop can start.
    assert tl["found"] and all(f["confidence"] in ("strong", "check") and ("reason" in f) == (f["confidence"] == "check") for f in tl["found"]), tl["found"]
    h = A.listen(A.decode(str(ROOT / "songs" / "Api Song.wav")))     # the song as the engine reads it
    part = A.drop_part(h)
    assert [f["t"] for f in tl["found"]] == [round(t, 3) for t, _, _ in part["events"]], (tl["found"], part["events"])
    for fps in (30, 60):                                             # each on its tick's own frame (a tie: the later one)
        assert [a for a, _, _ in A.with_drops(h, part=part, fps=fps).events] == [A.frame_at(f["tick"], A.RATE, fps) for f in tl["found"]]
    assert all(f["end"] > f["tick"] for f in tl["found"]), tl["found"]
    assert abs(tl["last"] - A.last_start(h)) < 1e-9 and tl["last"] < tl["seconds"] - 1.9, (tl["last"], tl["seconds"])
    code, out, err = call("drops", {"song": title, "drops": [30.5, "45 soft", 31.234]})
    print("drops:", code, out)
    assert code == 0 and out[0]["pinned"] == [30.5, 31.234, "45.00 soft"] and out[0]["source"] == "app", err[-800:]
    code, out, _ = call("settings", {"react": {"camera": 0.9}})
    assert json.loads(USER.read_text(encoding="utf-8"))["drops"][title] == [30.5, 31.234, "45.00 soft"], "settings dropped the drops"
    code, out, _ = call("drops", {"song": title, "drops": [99999]})
    assert code == 2 and "outside" in out[0]["message"], out
    code, out, _ = call("drops", {"song": title, "drops": [0.0004]})                          # no millisecond at all: refused
    assert code == 2 and "outside" in out[0]["message"], out
    code, out, _ = call("drops", {"song": title, "drops": ["45 climax", 30.5]})               # a main drop Phoenix Rising waits for
    assert code == 0 and out[0]["pinned"] == [30.5, "45.00 climax"], out
    assert json.loads(USER.read_text(encoding="utf-8"))["drops"][title] == [30.5, "45.00 climax"], "settings dropped the climax"
    code, out, _ = call("drops", {"song": title, "drops": [0.001, "30.0834 soft"]})            # the first tick takes a drop
    assert code == 0 and out[0]["pinned"] == [0.001, "30.083 soft"], out
    code, out, _ = call("drops", {"song": title, "drops": [round(tl["last"] + 0.5, 3)]})      # after the music: refused
    assert code == 2 and "after the music ends" in out[0]["message"], out
    code, out, _ = call("drops", {"song": title, "drops": [tl["last"]]})                      # its very end: kept
    assert code == 0 and out[0]["pinned"] == [tl["last"]], out
    code, out, _ = call("timeline", {"song": title, "points": 400})
    assert out[0]["pinned"] == [tl["last"]] and out[0]["source"] == "app" and all("confidence" in f for f in out[0]["found"]), out
    code, out, _ = call("drops", {"song": title, "drops": None})
    assert code == 0 and out[0]["source"] != "app", out
    # They're right (docs/AUDIO_TIMING_REVIEW.md 3): the finder's list saved as the editor saves it, with the snapshot of
    # its ticks; a fresh process reads both back, and a render's analysis (the settings' list), from a cold cache too,
    # draws the drops exactly as the finder's own does at both rates. A settings save keeps the snapshot; a list saved
    # without one, or for a song file that has changed since its timeline was read, keeps none.
    code, out, _ = call("timeline", {"song": title, "points": 400})
    tl = out[0]
    entries = [f["t"] if f["main"] else f"{f['t']:.3f} soft" for f in tl["found"]]
    kept = [{"t": f["t"], "tick": f["tick"], "end": f["end"], "next": f["next"]} for f in tl["found"]]
    assert tl["file"] and tl["kept"] is None and kept and all(k["tick"] < k["end"] for k in kept), tl
    code, out, err = call("drops", {"song": title, "drops": entries, "kept": kept, "file": tl["file"]})
    assert code == 0 and out[0]["kept"] == kept, (out, err[-800:])
    call("settings", {"react": {"camera": 0.8}})
    assert json.loads(USER.read_text(encoding="utf-8"))["found_drops"][title]["drops"] == kept, "a settings save let the snapshot go"
    shutil.rmtree(ROOT / ".cache", ignore_errors=True)                                        # a cold cache
    code, out, _ = call("timeline", {"song": title, "points": 400})
    assert out[0]["kept"] == kept and out[0]["source"] == "app" and len(out[0]["pinned"]) == len(entries), out[0]["pinned"]
    probe = ("import json, sys; from stviz import preview as P; s = sys.argv[1]; "
             "print(json.dumps({str(r): [P.features(s, r).events, P.features(s, r, pins=None).events] for r in (30, 60)}))")
    r = subprocess.run([PY, "-c", probe, str(ROOT / "songs" / "Api Song.wav")], capture_output=True, cwd=str(ROOT), env=env)
    drawn = json.loads(r.stdout.decode("utf-8").strip().splitlines()[-1])
    assert all(mine == own and mine for mine, own in drawn.values()), (drawn, r.stderr.decode("utf-8", "replace")[-800:])
    code, out, _ = call("drops", {"song": title, "drops": entries, "kept": kept, "file": "1:2"})      # another file's ticks
    assert code == 0 and out[0]["kept"] is None and "found_drops" not in json.loads(USER.read_text(encoding="utf-8")), out
    code, out, _ = call("drops", {"song": title, "drops": entries, "kept": kept})                    # the file as it is now
    assert out[0]["kept"] == kept, out
    code, out, _ = call("drops", {"song": title, "drops": entries})                                  # an edit by hand: none kept
    assert out[0]["kept"] is None, out
    code, out, _ = call("drops", {"song": title, "drops": None})
    assert code == 0 and "found_drops" not in json.loads(USER.read_text(encoding="utf-8")), "forgetting the list forgets its snapshot"
    # A song's own colours (the app's Colours sheet): what to start from, saved, kept by a settings save, listed, used by
    # a still (and an unsaved one given with the picture), refused when wrong, let go.
    code, out, err = call("colors", {"song": title})
    c = out[0]
    print("colors:", code, c.get("cover"), len(c.get("palettes", {})), c.get("colors"))
    assert code == 0 and len(c["cover"]) == 5 and c["emblem"][2].startswith("#") and len(c["palettes"]) == 16 and c["colors"] is None, (out, err[-800:])
    own = {"from": "ember", "hue": 30, "vivid": 1.2, "stops": [None, None, "#FF0000", None, None]}
    code, out, err = call("colors", {"song": title, "set": own})
    assert code == 0 and out[0]["colors"] == {"from": "ember", "hue": 30.0, "vivid": 1.2, "stops": [None, None, "#ff0000", None, None]}, (out, err[-800:])
    call("settings", {"react": {"camera": 0.9}})
    assert json.loads(USER.read_text(encoding="utf-8"))["colors"][title]["from"] == "ember", "settings dropped the songs' own colours"
    # The badge's equalizer is the song's own choice in the same table (off unless chosen; true or false).
    code, out, err = call("colors", {"song": title, "set": {**own, "equalizer": True}})
    assert code == 0 and out[0]["colors"]["equalizer"] is True, (out, err[-800:])
    code, out, _ = call("colors", {"song": title, "set": {**own, "equalizer": "on"}})
    assert code == 2, out
    code, out, err = call("colors", {"song": title, "set": own})
    assert code == 0 and "equalizer" not in out[0]["colors"], out
    code, out, _ = call("info")
    assert next(s for s in out[0]["songs"] if s["title"] == title)["colors"]["hue"] == 30.0, out[0]["songs"]
    with tempfile.TemporaryDirectory() as d:
        pics = [{"look": "default_v3", "at": "drop", "out": str(Path(d) / "own.png")},
                {"look": "default_v3", "at": "drop", "out": str(Path(d) / "none.png"), "colors": None},
                {"look": "aurora", "at": "drop", "out": str(Path(d) / "world.png"), "colors": {"hue": -90}}]
        code, out, err = call("still", {"song": str(ROOT / "songs" / "Api Song.wav"), "width": 320, "height": 180, "items": pics})
        print("stills in own colours:", code, [(o["look"], bool(o["path"])) for o in out])
        assert code == 0 and all(o["path"] for o in out), (out, err[-800:])
        from PIL import Image
        a, b = (np.asarray(Image.open(Path(d) / n).convert("RGB"), np.float32) for n in ("own.png", "none.png"))
        assert np.abs(a - b).mean() > 2.0, "the song's own colours did not change its picture"
    # The middle of the Default looks for this song: its cover, in place of the badge.
    with tempfile.TemporaryDirectory() as d:
        pics = [{"look": "default_v3", "at": "calm", "out": str(Path(d) / "badge.png"), "colors": None},
                {"look": "default_v3", "at": "calm", "out": str(Path(d) / "cover.png"), "colors": {"badge": "cover"}}]
        code, out, err = call("still", {"song": str(ROOT / "songs" / "Api Song.wav"), "width": 320, "height": 180, "items": pics})
        assert code == 0 and all(o["path"] for o in out), (out, err[-800:])
        from PIL import Image
        a, b = (np.asarray(Image.open(Path(d) / n).convert("RGB"), np.float32)[60:120, 130:190] for n in ("badge.png", "cover.png"))
        assert np.abs(a - b).mean() > 2.0, "the cover did not take the badge's place"
    code, out, _ = call("colors", {"song": title, "set": {"badge": "cover"}})
    assert code == 0 and out[0]["colors"] == {"badge": "cover"}, out
    # How the song's picture reacts, in place of Settings' (the Colors sheet too): kept as given (even 1: Settings may
    # say otherwise), no recolouring, laid over Settings' in the engine, and in its pictures.
    from stviz import cover as C
    code, out, _ = call("colors", {"song": title, "set": {"react": {"camera": 0.5, "flash": 0, "kick_light": 1}}})
    assert code == 0 and out[0]["colors"] == {"react": {"camera": 0.5, "kick_light": 1.0, "flash": 0.0}}, out
    assert not C.recolored(out[0]["colors"]) and C.recolored({"hue": 10, "react": {"flash": 0}})
    assert C.reacting({"camera": 0.9, "kick_light": 1.0, "flash": 1.0}, {"react": {"camera": 0.5}}) == {"camera": 0.5, "kick_light": 1.0, "flash": 1.0}
    assert C.reacting({"camera": 0.9}, None) == {"camera": 0.9}
    with tempfile.TemporaryDirectory() as d:
        calm, wild = {"react": {"camera": 0, "kick_light": 0, "flash": 0}}, {"react": {"camera": 2, "kick_light": 2, "flash": 2}}
        pics = [{"look": "default_v3", "at": "drop", "out": str(Path(d) / "calm.png"), "colors": calm},
                {"look": "default_v3", "at": "drop", "out": str(Path(d) / "wild.png"), "colors": wild}]
        code, out, err = call("still", {"song": str(ROOT / "songs" / "Api Song.wav"), "width": 320, "height": 180, "items": pics})
        assert code == 0 and all(o["path"] for o in out), (out, err[-800:])
        from PIL import Image
        a, b = (np.asarray(Image.open(Path(d) / n).convert("RGB"), np.float32) for n in ("calm.png", "wild.png"))
        print("a drop with no reactions against twice Settings':", round(float(np.abs(a - b).mean()), 2))
        assert np.abs(a - b).mean() > 1.0, "the song's own reactions did not reach its picture"
    for bad in ({"hue": 400}, {"from": "no such palette"}, {"stops": ["#ff0000"]}, {"vivid": "high"}, {"glow": 1}, {"badge": ""},
                {"react": {"camera": 3}}, {"react": {"zoom": 1}}, {"react": 1}, {"react": {"flash": True}}):
        code, out, _ = call("colors", {"song": title, "set": bad})
        assert code == 2 and out[0]["event"] == "error", (bad, out)
    code, out, _ = call("colors", {"song": title, "set": {"hue": 0, "vivid": 1}})      # changes nothing: none kept
    assert code == 0 and out[0]["colors"] is None and "colors" not in json.loads(USER.read_text(encoding="utf-8")), out
    # A song's footage: none at first, a file that is not a video refused and not kept, a video taken, told how long it is
    # against the song, listed, kept by a settings save, shown by the look "Footage", let go.
    code, out, err = call("footage", {"song": title})
    assert code == 0 and out[0]["footage"] is None and out[0]["problem"] is None, (out, err[-800:])
    with tempfile.TemporaryDirectory() as d:
        code, out, _ = call("footage", {"song": title, "set": str(ROOT / "songs" / "no such film.mp4")})
        assert code == 2 and out[0]["event"] == "error" and "footage" not in json.loads(USER.read_text(encoding="utf-8")), out
        film, long = Path(d) / "film.mp4", next(s for s in call("info")[1][0]["songs"] if s["title"] == title)["seconds"]
        for seconds, short in ((2.0, True), (long + 1.0, False)):
            subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "lavfi", "-i", f"color=c=0xc02040:s=320x180:r=30:d={seconds}", "-pix_fmt", "yuv420p", str(film)], check=True)
            code, out, err = call("footage", {"song": title, "set": str(film)})
            print("footage:", code, out[0].get("about"), out[0].get("problem"))
            assert code == 0 and Path(out[0]["footage"]) == film and out[0]["about"]["width"] == 320 and (out[0]["problem"] is not None) == short, (out, err[-800:])
        call("settings", {"react": {"camera": 0.9}})
        code, out, _ = call("info")
        assert Path(next(s for s in out[0]["songs"] if s["title"] == title)["footage"]) == film, "a settings save dropped the song's footage"
        pics = [{"look": "footage", "at": "drop", "out": str(Path(d) / "film.png")}]
        code, out, err = call("still", {"song": str(ROOT / "songs" / "Api Song.wav"), "width": 320, "height": 180, "items": pics})
        assert code == 0 and out[0]["path"], (out, err[-800:])
        from PIL import Image
        seen = np.asarray(Image.open(Path(d) / "film.png").convert("RGB"), np.float32).mean((0, 1))
        assert np.abs(seen - (0xc0, 0x20, 0x40)).max() < 6, f"the picture is not the footage: {seen}"
        # In pieces, each with the second where it begins. A story that has the look in one part needs footage there only: the
        # command says where that is, and a part that has none, or too little, is named.
        story = {"song": title, "look": "aurora", "parts": {"drop": "footage"}}
        code, out, err = call("footage", {**story, "set": None})
        assert code == 0 and out[0]["footage"] is None and out[0]["problem"] is None and len(out[0]["missing"]) == 1, (out, err[-800:])
        begins, ends = out[0]["missing"][0]
        print("the drop's part shows footage from", begins, "to", ends, "of", long)
        assert 15 < begins < 25 and begins + 4 < ends < long, out
        for name, seconds in (("one.mp4", 3.0), ("two.mp4", ends - begins - 2.0), ("short.mp4", ends - begins - 5.0)):
            subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "lavfi", "-i", f"color=c=0x20c040:s=320x180:r=60:d={seconds}", "-pix_fmt", "yuv420p", str(Path(d) / name)], check=True)
        one, two, short = ({"file": str(Path(d) / name), "at": at} for name, at in (("one.mp4", begins), ("two.mp4", begins + 3), ("short.mp4", begins + 3)))
        code, out, err = call("footage", {**story, "set": [short, one]})
        print("too short:", out[0].get("problem"), out[0].get("missing"))
        assert code == 0 and "short.mp4" in out[0]["problem"] and len(out[0]["missing"]) == 1, (out, err[-800:])
        assert np.abs(np.subtract(out[0]["missing"][0], (ends - 2, ends))).max() < 0.02, out   # ffmpeg makes a clip of whole frames
        assert [p["at"] for p in out[0]["pieces"]] == [begins, begins + 3], "the pieces come in the order in which they begin"
        code, out, err = call("footage", {**story, "set": [two, one]})
        assert code == 0 and out[0]["problem"] is None and out[0]["missing"] == [] and out[0]["pieces"][1]["about"]["fps"] == 60, (out, err[-800:])
        kept = json.loads(USER.read_text(encoding="utf-8"))["footage"][title]
        assert [p["at"] for p in kept] == [begins, begins + 3] and Path(kept[1]["file"]).name == "two.mp4", kept
        assert next(s for s in call("info")[1][0]["songs"] if s["title"] == title)["footage"] == kept
        # The look on its own shows it all song long, so there is too little of it.
        code, out, _ = call("footage", {"song": title})
        assert code == 0 and "0:00.0" in out[0]["problem"] and len(out[0]["missing"]) == 2, out
        for bad in ([one, one], [{"file": one["file"]}], [{"file": one["file"], "at": -1}], [one, {**two, "at": long + 5}], [one, {**two, "file": str(Path(d) / "gone.mp4")}], 7, [""]):
            code, out, _ = call("footage", {**story, "set": bad})
            assert code == 2 and out[0]["event"] == "error", (bad, out)
        assert json.loads(USER.read_text(encoding="utf-8"))["footage"][title] == kept, "what was refused is not kept"
        # A piece whose file is gone can stay while another one is taken away.
        (Path(d) / "two.mp4").unlink()
        code, out, _ = call("footage", {**story, "set": [two]})
        assert code == 0 and "not there any more" in out[0]["problem"] and out[0]["pieces"][0]["about"] is None, out
        # Judged at the rate of the quality asked for, as the video is. 601 frames at 60 a second are 301 at 30, a sixtieth of a
        # second more: a clip of 9.02 s is enough for High and too short for Draft, which then makes no video, and says the same.
        code, out, _ = call("footage", {**story, "quality": "nonsense"})
        assert code == 2 and "nonsense" in out[0]["message"], out
        odd, clip = ROOT / "songs" / "Odd Length.wav", Path(d) / "nearly.mp4"
        subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "lavfi", "-i", "aevalsrc=0.5*sin(400*t)*exp(-12*mod(t\\,0.5)):s=48000", "-af", "atrim=end_sample=480800", str(odd)], check=True)
        subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "lavfi", "-i", "testsrc2=s=320x180:r=50", "-frames:v", "451", "-pix_fmt", "yuv420p", str(clip)], check=True)
        said = {}
        for quality, change in (("high", {"set": str(clip)}), ("draft", {}), ("4k", {}), (None, {})):
            code, out, err = call("footage", {"song": "Odd Length", "look": "footage", **({"quality": quality} if quality else {}), **change})
            assert code == 0 and out[0]["fps"] == (30 if quality == "draft" else 60), (out, err[-800:])
            said[quality] = out[0]["problem"], out[0]["missing"]
        print("at each quality:", said)
        assert said["high"] == said["4k"] == said[None] == (None, []) and said["draft"][1][0][0] == 9.033 and "nearly.mp4" in said["draft"][0], said
        code, out, err = call("render", {"songs": ["Odd Length"], "look": "footage", "quality": "draft", "settings": {"output_dir": str(Path(d) / "out")}})
        print("a draft of it:", code, out[-1])
        assert code != 0 and any(said["draft"][0] in e.get("message", "") for e in out) and not list((Path(d) / "out").glob("*.mp4")), (out, err[-800:])
        # The app does it in two steps: what takes time is judged and nothing is written, then it is written and nothing judged.
        def kept_of_odd():
            return json.loads(USER.read_text(encoding="utf-8")).get("footage", {}).get("Odd Length")
        call("footage", {"song": "Odd Length", "set": None})
        code, out, err = call("footage", {"song": "Odd Length", "look": "footage", "set": str(clip), "check": True})
        assert code == 0 and Path(out[0]["footage"]) == clip and out[0]["pieces"] and kept_of_odd() is None, (out, err[-800:])
        code, out, _ = call("footage", {"song": "Odd Length", "look": "footage", "set": str(Path(d) / "gone.mp4"), "check": True})
        assert code == 2 and kept_of_odd() is None, out
        code, out, err = call("footage", {"song": "Odd Length", "set": str(clip), "checked": True})
        assert code == 0 and Path(kept_of_odd()) == clip, (out, err[-800:])
        # Two on one frame of a draft and not of High: kept, and the draft says why it cannot be made. On one thousandth: never.
        near = [{"file": str(clip), "at": 3.0}, {"file": str(clip), "at": 3.012}]
        code, out, _ = call("footage", {"song": "Odd Length", "look": "footage", "quality": "draft", "set": near})
        assert code == 0 and "begin on the same frame of the video (90 at 30 a second" in out[0]["problem"] and kept_of_odd() == near, out
        assert "same frame" not in (call("footage", {"song": "Odd Length", "look": "footage", "quality": "high"})[1][0]["problem"] or ""), "High has a frame for each"
        code, out, _ = call("footage", {"song": "Odd Length", "set": [near[0], {**near[1], "at": 3.0004}]})
        assert code == 2 and kept_of_odd() == near, out
        # The song is replaced by a shorter one, and both of its pieces begin after its end: they go one by one, however their paths
        # are written. None can be put there anew.
        late = [{"file": str(clip), "at": 8.0}, {"file": str(clip), "at": 9.0}]
        assert call("footage", {"song": "Odd Length", "set": late})[0] == 0
        subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "lavfi", "-i", "aevalsrc=0.5*sin(400*t)*exp(-12*mod(t\\,0.5)):s=48000:d=5", str(odd)], check=True)
        for bad in ([{**late[0], "at": 7.0}], [late[0], {**late[1], "at": 9.5}]):
            code, out, _ = call("footage", {"song": "Odd Length", "set": bad})
            assert code == 2 and "the song ends at 0:05.0" in out[0]["message"] and kept_of_odd() == late, out
        code, out, _ = call("footage", {"song": "Odd Length", "set": [{**late[1], "file": str(clip).upper().replace("\\", "/")}]})
        assert code == 0 and [piece["at"] for piece in kept_of_odd()] == [9.0], out
        code, out, _ = call("footage", {"song": "Odd Length", "set": None})
        assert code == 0 and kept_of_odd() is None, out
        odd.unlink()
        # The song written down for the program that makes footage: a row for each frame.
        code, out, err = call("score", {"song": title, "fps": 30, "out": str(Path(d) / "score.json")})
        score = json.loads((Path(d) / "score.json").read_text(encoding="utf-8"))
        assert code == 0 and score["fps"] == 30 and len(score["curves"]["bass"]) == score["frames"] == round(score["seconds"] * 30), (out, err[-800:])
    code, out, _ = call("footage", {"song": title, "set": None})
    assert code == 0 and out[0]["footage"] is None and "footage" not in json.loads(USER.read_text(encoding="utf-8")), out
    # The arithmetic the app's swatches repeat (ui/src/colors.rs tests the same example).
    from stviz import cover as C
    tuned = C.tune(["#05061a", "#1b2f8f", "#19c8ff", "#8a4dff", "#ff4de1"], {"hue": 40, "vivid": 1.5, "stops": [None, None, None, "#123456", None]})
    print("tuned:", tuned)
    assert tuned == ["#0f0016", "#540b80", "#96b4fe", "#123456", "#ff6c7e"], tuned
    # Lyrics: given in the app, switched off and on for the song, an LRC used as it is, forgotten. (Timing them by
    # listening needs the speech model, a download: not tested here. python -m stviz.timing checks the matching.)
    code, out, err = call("info")
    assert code == 0 and next(s for s in out[0]["songs"] if s["title"] == title)["lyrics_checks"] == 0, out[0]["songs"]
    code, out, err = call("lyrics", {"song": title, "text": "[Chorus]\nFirst line here\n\nSecond line"})
    ly = out[0]
    print("lyrics:", code, {k: ly.get(k) for k in ("timed", "from", "on", "model")})
    assert code == 0 and ly["from"] == "app" and ly["written"].startswith("[Chorus]") and ly["timed"] is None and ly["lines"] == [], err[-800:]
    code, out, _ = call("lyrics", {"song": title, "on": False})
    assert code == 0 and out[0]["on"] is False and json.loads(USER.read_text(encoding="utf-8"))["lyrics_off"] == [title], out
    call("settings", {"react": {"camera": 0.9}})
    assert json.loads(USER.read_text(encoding="utf-8"))["lyrics_off"] == [title], "settings dropped the songs whose lyrics are off"
    code, out, _ = call("lyrics", {"song": title, "style": "rise"})
    assert code == 0 and out[0]["style"] == "rise" and json.loads(USER.read_text(encoding="utf-8"))["lyrics_styles"] == {title: "rise"}, out
    call("settings", {"react": {"camera": 0.9}})
    assert json.loads(USER.read_text(encoding="utf-8"))["lyrics_styles"] == {title: "rise"}, "settings dropped the songs' own styles"
    code, out, _ = call("lyrics", {"song": title, "style": "halo"})
    assert code == 2, out
    code, out, _ = call("lyrics", {"song": title, "style": None})
    assert code == 0 and out[0]["style"] is None and "lyrics_styles" not in json.loads(USER.read_text(encoding="utf-8")), out
    code, out, _ = call("lyrics", {"song": title, "skip_parens": True})
    assert code == 0 and out[0]["skip_parens"] is True and json.loads(USER.read_text(encoding="utf-8"))["lyrics_no_parens"] == [title], out
    code, out, _ = call("lyrics", {"song": title, "skip_parens": False})
    assert code == 0 and out[0]["skip_parens"] is False and "lyrics_no_parens" not in json.loads(USER.read_text(encoding="utf-8")), out
    code, out, _ = call("lyrics", {"song": title, "on": True})
    assert code == 0 and out[0]["on"] is True and "lyrics_off" not in json.loads(USER.read_text(encoding="utf-8")), out
    # Timing by hand (the app's timing editor): a line kept without a time and a doubt survive; the written lyrics stay.
    hand = [{"t0": 10.0, "text": "First line here", "words": [10.0, 10.4, 10.9], "end": 11.6, "check": None},
            {"t0": None, "text": "Second line", "words": [], "end": None, "check": "moved"}]
    code, out, err = call("lyrics", {"song": title, "timing": {"lines": hand}})
    tl = out[0].get("timed_lines", []) if code == 0 else []
    print("timing by hand:", code, {k: out[0].get(k) for k in ("timed", "from", "before", "marked")}, tl)
    assert code == 0 and out[0]["timed"] == "hand" and out[0]["from"] == "app" and (ROOT / "lyrics" / f"{title}.txt").is_file(), err[-800:]
    assert [l["t0"] for l in tl] == [10.0, None] and tl[1]["check"] == "moved" and tl[0]["words"] == [10.0, 10.4, 10.9] and tl[0]["end"] == 11.6, tl
    assert out[0]["lines"] == [[10.0, "First line here"]] and out[0]["before"] is False and out[0]["marked"] is True, out
    code, out, _ = call("info")                                             # the song list says one line is doubted
    assert next(s for s in out[0]["songs"] if s["title"] == title)["lyrics_checks"] == 1, out[0]["songs"]
    left = [dict(hand[0]), dict(hand[1], out=True)]                         # left out of the video: not to check
    code, out, _ = call("lyrics", {"song": title, "timing": {"lines": left}})
    assert code == 0 and [l["out"] for l in out[0]["timed_lines"]] == [False, True], out
    code, out, _ = call("info")
    assert next(s for s in out[0]["songs"] if s["title"] == title)["lyrics_checks"] == 0, out[0]["songs"]
    code, out, _ = call("lyrics", {"song": title, "timing": {"lines": [{"t0": 5, "text": "a"}, {"t0": 4, "text": "b"}]}})
    assert code == 2, out                                                   # times that do not rise are refused
    code, out, _ = call("lyrics", {"song": title, "forget_timing": True})
    assert code == 0 and out[0]["timed"] is None and out[0]["written_lines"] == ["First line here", "Second line"], out
    code, out, _ = call("lyrics", {"song": title, "text": "[00:10.00]First line here\n[00:14.50]Second line\n"})
    assert code == 0 and out[0]["timed"] == "own" and out[0]["lines"] == [[10.0, "First line here"], [14.5, "Second line"]], out
    # Over an LRC that was given: it is kept once, beside, and "forget_timing" brings it back.
    two = lambda a: {"lines": [{"t0": a, "text": "First line here"}, {"t0": 14.5, "text": "Second line"}]}
    code, out, _ = call("lyrics", {"song": title, "timing": two(10.2)})
    assert code == 0 and out[0]["timed"] == "hand" and out[0]["before"] is True and out[0]["lines"][0] == [10.2, "First line here"], out
    call("lyrics", {"song": title, "timing": two(10.3)})
    assert "[00:10.00]First line here" in (ROOT / "lyrics" / f"{title}.before.lrc").read_text(encoding="utf-8"), "the timing before was not kept"
    code, out, _ = call("lyrics", {"song": title, "forget_timing": True})
    assert code == 0 and out[0]["timed"] == "own" and out[0]["lines"][0] == [10.0, "First line here"] and out[0]["before"] is False, out
    code, out, _ = call("info")
    assert next(s for s in out[0]["songs"] if s["title"] == title)["lyrics"] == "timed", "the song list does not know its lyrics"
    code, out, _ = call("lyrics", {"song": title, "text": ""})
    assert code == 0 and out[0]["timed"] is None and (ROOT / "lyrics" / f"{title}.lrc.old").is_file(), out   # the owner's own LRC is kept aside
    # An LRC from another program in Windows' "ANSI" (not UTF-8): read, its é kept; the first save by hand over it keeps
    # it beside (a copy: the song has an LRC at every moment).
    ansi = "[00:10.00]Café line here\n[00:14.50]Second line\n".encode("cp1252")
    (ROOT / "lyrics" / f"{title}.lrc").write_bytes(ansi)
    code, out, err = call("lyrics", {"song": title})
    print("ANSI LRC:", code, out[0].get("timed"), out[0].get("lines"))
    assert code == 0 and out[0]["timed"] == "own" and out[0]["lines"][0] == [10.0, "Café line here"], (out, err[-800:])
    code, out, _ = call("lyrics", {"song": title, "timing": two(10.2)})
    assert code == 0 and (ROOT / "lyrics" / f"{title}.before.lrc").read_bytes() == ansi, "the timing before was not kept as it was, byte for byte"
    code, out, _ = call("lyrics", {"song": title, "forget_timing": True})
    assert code == 0 and out[0]["lines"][0] == [10.0, "Café line here"], out
    # Words given again (Edit…, Save). The same lines keep the timing; corrected ones carry a timing by hand over: an
    # unchanged line keeps its time, one corrected a little keeps its start, a new one waits to be set by hand.
    code, out, _ = call("lyrics", {"song": title, "text": "First line here\nSecond line"})
    assert code == 0 and out[0]["timed"] is None, out                    # new words over an LRC given: it goes aside
    code, out, _ = call("lyrics", {"song": title, "timing": {"lines": [{"t0": 10.0, "text": "First line here"}, {"t0": 14.5, "text": "Second line"}]}})
    assert code == 0 and out[0]["timed"] == "hand", out
    code, out, _ = call("lyrics", {"song": title, "text": "First line here\n\nSecond line\n"})
    assert code == 0 and out[0]["timed"] == "hand" and [l["t0"] for l in out[0]["timed_lines"]] == [10.0, 14.5], ("the same words took the timing", out)
    code, out, _ = call("lyrics", {"song": title, "text": "First line here\nSecond lines\nA new line"})
    tl = out[0]["timed_lines"] if code == 0 else []
    print("words corrected:", code, out[0].get("timed"), [(l["t0"], l["text"]) for l in tl])
    assert code == 0 and out[0]["timed"] == "hand" and [l["t0"] for l in tl] == [10.0, 14.5, None] and tl[1]["text"] == "Second lines", out
    assert (ROOT / "lyrics" / f"{title}.lrc.old").is_file(), "the whole timing before the new words is kept beside"
    # A timing that lacks a written line (before 0.1.0.67 a line such as "Break the silence" was taken for a section
    # label): the editor gets it, untimed, to be set; the file is not touched until the editor saves.
    lrc = ROOT / "lyrics" / f"{title}.lrc"
    lrc.write_text("".join(l for l in lrc.read_text(encoding="utf-8").splitlines(True) if "A new line" not in l), encoding="utf-8")
    code, out, _ = call("lyrics", {"song": title})
    tl = out[0]["timed_lines"] if code == 0 else []
    assert code == 0 and [(l["t0"], l["text"]) for l in tl] == [(10.0, "First line here"), (14.5, "Second lines"), (None, "A new line")], out
    assert "A new line" not in lrc.read_text(encoding="utf-8"), "shown, not written"
    # Timing by listening takes minutes: a timing by hand saved meanwhile is not written over.
    from stviz import timing as T                                           # noqa: E402
    with tempfile.TemporaryDirectory() as d:
        f = Path(d) / "x.lrc"
        assert T.write_if_unchanged(f, "auto\n", None) and f.read_text(encoding="utf-8") == "auto\n"
        f.write_text("[re:hand]\n", encoding="utf-8")                        # the app saved a timing by hand meanwhile
        assert not T.write_if_unchanged(f, "auto again\n", "auto\n") and f.read_text(encoding="utf-8") == "[re:hand]\n", "a timing by hand was written over"
    code, out, _ = call("speech", {})                                       # a request on stdin: without one it waits for it
    assert code == 0 and isinstance(out[0]["ready"], bool) and out[0]["to_fetch"] >= 0, out
    code, out, _ = call("drums", {})                                        # the drum model: here or not, never downloaded unasked
    assert code == 0 and out[0]["ready"] == (out[0]["to_fetch"] == 0), out
    code, out, _ = call("settings", {"timing": {"real_drums": True}})
    assert code == 0 and out[0]["settings"]["timing"]["real_drums"] is True, out
    code, out, _ = call("settings", {"look": {"lyrics_room": False, "lyrics_style": "cinema"}})
    assert code == 0 and out[0]["settings"]["look"]["lyrics_room"] is False and out[0]["settings"]["look"]["lyrics_style"] == "cinema", out
    code, out, _ = call("settings", {"look": {"lyrics_style": "halo"}})
    assert code == 2 and "one of" in out[0]["message"], out                   # a style that is not offered is refused
    # The colours of the middle (Settings, Logo and cover): a badge in each look's colours unless switched off, the cover
    # only when switched on.
    code, out, _ = call("settings", {})
    assert code == 0 and (out[0]["settings"]["look"]["badge_recolor"], out[0]["settings"]["look"]["cover_recolor"]) == (True, False), out
    code, out, _ = call("settings", {"look": {"badge_recolor": False, "cover_recolor": True}})
    assert code == 0 and (out[0]["settings"]["look"]["badge_recolor"], out[0]["settings"]["look"]["cover_recolor"]) == (False, True), out
    code, out, _ = call("settings", {"look": {"cover_recolor": "yes"}})
    assert code == 2 and "true or false" in out[0]["message"], out
    call("settings", {})
    # A look's own ring (the app's Ring row, [look] rings): refused when not a style's name, saved and listed; its
    # pictures draw it when no ring is asked for, as one asked for with that ring does; let go, the look's first again.
    ringed = next(v for v in i["visuals"] if len(v["rings"]) > 1)
    style = ringed["rings"][-1]
    code, out, _ = call("settings", {"look": {"rings": {ringed["id"]: 3}}})
    assert code == 2 and "ring style" in out[0]["message"], out
    code, out, _ = call("settings", {"look": {"rings": {ringed["id"]: style}}})
    assert code == 0 and out[0]["settings"]["look"]["rings"] == {ringed["id"]: style}, out
    with tempfile.TemporaryDirectory() as d:
        song = str(ROOT / "songs" / "Api Song.wav")
        def ring_still(name, **ask):
            code, out, err = call("still", {"song": song, "width": 320, "height": 180, **ask,
                                            "items": [{"look": ringed["id"], "at": "drop", "out": str(Path(d) / name)}]})
            assert code == 0 and out[0]["path"], (out, err[-800:])
            return (Path(d) / name).read_bytes()
        own, asked = ring_still("own.png"), ring_still("asked.png", ring=style)
        call("settings", {})
        first = ring_still("first.png")
        print("a look's own ring:", ringed["id"], style, "| drawn as asked:", own == asked, "| not the first:", own != first)
        assert own == asked and own != first, f"{ringed['id']}'s own ring ({style}) was not drawn"
    with tempfile.TemporaryDirectory() as d:
        code, out, err = call("audio", {"song": title, "start": 20, "seconds": 3, "out": str(Path(d) / "a.wav")})
        print("audio:", code, out)
        assert code == 0 and Path(out[0]["path"]).stat().st_size > 500000, err[-800:]
        # The whole song for the timing editor: up to 30 minutes are asked; a short song comes whole, at 48 kHz.
        code, out, err = call("audio", {"song": title, "start": 0, "seconds": 1800, "out": str(Path(d) / "whole.wav")})
        with wave.open(out[0]["path"]) as w:
            rate, frames = w.getframerate(), w.getnframes()
        print("whole song:", code, rate, round(frames / rate, 1), "s")
        assert code == 0 and rate == 48000 and frames / rate > 40, (rate, frames, err[-800:])
        # Past 15 minutes the whole song comes at 24 kHz: no more memory in the app than 15 minutes take.
        long_song = ROOT / "songs" / "Long Quiet.flac"
        subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "lavfi", "-i", "anullsrc=r=48000:cl=stereo", "-t", "960", "-c:a", "flac", str(long_song)], check=True)
        code, out, err = call("audio", {"song": "Long Quiet", "start": 0, "seconds": 1800, "out": str(Path(d) / "long.wav")})
        with wave.open(out[0]["path"]) as w:
            rate, frames = w.getframerate(), w.getnframes()
        print("a song past 15 minutes:", code, rate, round(frames / rate), "s")
        assert code == 0 and rate == 24000 and frames / rate > 950, (rate, frames, err[-800:])
        long_song.unlink()
    # A chosen value stays chosen; moved back to config.toml's, it is let go; a quality that no longer exists is let go.
    call("settings", {"video": {"quality": "draft"}})
    assert json.loads(USER.read_text(encoding="utf-8")).get("video") == {"quality": "draft"}
    call("settings", {"video": {"quality": i["quality"]}})
    assert "video" not in json.loads(USER.read_text(encoding="utf-8")), "moving back to the default did not un-pin"
    code, out, _ = call("settings", {"video": {"quality": "gone_in_an_update"}})
    assert code == 0 and "video" not in json.loads(USER.read_text(encoding="utf-8")), out
shutil.rmtree(_copy.name, ignore_errors=True)
print("API OK")
