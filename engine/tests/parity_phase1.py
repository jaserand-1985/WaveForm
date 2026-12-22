"""Python-vs-Rust parity test for Phase 1 of the WaveForm engine port."""
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import wave
from pathlib import Path

import numpy as np
from PIL import Image

REPO = Path(__file__).resolve().parents[2]
PY = REPO / ".venv" / "Scripts" / "python.exe"
RS_BIN = Path(os.environ.get("WAVEFORM_ENGINE") or REPO / "engine/target/debug/waveform-engine.exe")     # or WaveForm.exe, which answers the same
FIXED_NS = 1_750_000_000_123_456_700

sys.path.insert(0, str(REPO))
from stviz import analyze as A  # noqa: E402


def hex_to_rgb(h: str) -> tuple[int, int, int]:
    h = h.lstrip("#")
    return int(h[0:2], 16), int(h[2:4], 16), int(h[4:6], 16)


def make_copy(base: Path, name: str, wav_bytes: bytes, cover_png: Path) -> Path:
    root = base / name
    for d in ("stviz", "shaders", "assets"):
        shutil.copytree(REPO / d, root / d, ignore=shutil.ignore_patterns("__pycache__"))
    for f in ("config.toml", "palettes.json"):
        shutil.copy2(REPO / f, root / f)
    songs = root / "songs"
    songs.mkdir()
    wav_path = songs / "Parity Wav.wav"
    with wave.open(str(wav_path), "wb") as w:
        w.setnchannels(2)
        w.setsampwidth(2)
        w.setframerate(48000)
        w.writeframes(wav_bytes)
    mp4_path = songs / "Parity Cover.mp4"
    r = subprocess.run(
        [
            "ffmpeg", "-y", "-v", "error",
            "-loop", "1", "-i", str(cover_png),
            "-i", str(wav_path),
            "-t", "10",
            "-c:v", "libx264", "-pix_fmt", "yuv420p", "-r", "1",
            "-c:a", "aac", "-b:a", "128k",
            "-shortest",
            str(mp4_path),
        ],
        capture_output=True,
        text=True,
    )
    assert r.returncode == 0, f"ffmpeg failed making synthetic mp4: {r.stderr}"
    toml_text = (root / "config.toml").read_text(encoding="utf-8")
    folder = json.dumps(str(songs), ensure_ascii=False)
    toml_text, count = re.subn(r"^songs_dir\s*=.*$", lambda _: f"songs_dir = {folder}", toml_text, count=1, flags=re.M)
    if count != 1:
        raise RuntimeError("Could not point the test configuration at the synthetic songs")
    (root / "config.toml").write_text(toml_text, encoding="utf-8")
    lrc = root / "lyrics" / "Parity Wav.lrc"
    lrc.parent.mkdir()
    lrc.write_text(
        "[re:WaveForm, timed automatically (3)]\n[check:1 unheard,2 moved]\n[out:2]\n"
        "[00:01.00]Line one\n[00:02.00]Line two\n",
        encoding="utf-8",
    )
    os.utime(lrc, ns=(FIXED_NS, FIXED_NS))
    return root


def run_py(root: Path, cmd: str, req=None):
    env = dict(os.environ, PYTHONPATH=str(root))
    r = subprocess.run(
        [str(PY), "-m", "stviz.api", cmd],
        input=json.dumps({} if req is None else req).encode("utf-8"),
        capture_output=True,
        cwd=str(root),
        env=env,
    )
    lines = [json.loads(line) for line in r.stdout.decode("utf-8").splitlines() if line.strip()]
    return r.returncode, lines, r.stderr.decode("utf-8", "replace")


def run_rs(root: Path, cmd: str, req=None):
    r = subprocess.run(
        [str(RS_BIN), "--engine", "--root", str(root), cmd],
        input=json.dumps({} if req is None else req).encode("utf-8"),
        capture_output=True,
        cwd=str(root),
    )
    lines = [json.loads(line) for line in r.stdout.decode("utf-8").splitlines() if line.strip()]
    return r.returncode, lines, r.stderr.decode("utf-8", "replace")


def probe_wav(path: Path) -> tuple[float, int, int]:
    r = subprocess.run(
        [
            "ffprobe", "-v", "error", "-select_streams", "a:0",
            "-show_entries", "stream=sample_rate,channels:format=duration",
            "-of", "json", str(path),
        ],
        capture_output=True,
        text=True,
    )
    assert r.returncode == 0, r.stderr
    d = json.loads(r.stdout)
    return float(d["format"]["duration"]), int(d["streams"][0]["sample_rate"]), int(d["streams"][0]["channels"])


def fixture_settings(settings: dict, root: Path) -> dict:
    # Each engine sees its own fixture folder. Check that path before comparing the rest.
    assert Path(settings["songs_dir"]) == root / "songs", settings["songs_dir"]
    return {k: v for k, v in settings.items() if k != "songs_dir"}


def main() -> None:
    assert RS_BIN.is_file(), f"Missing Rust binary: {RS_BIN}"
    with tempfile.TemporaryDirectory(prefix="wf-parity-p1-") as tmp:
        base = Path(tmp)
        pcm = (np.clip(A.synth_song()[: 48000 * 10], -1, 1) * 32767).astype("<i2").tobytes()

        # Synthetic 512x512 cover with vivid teal/orange gradient and black letterbox bars
        arr = np.zeros((512, 512, 3), dtype=np.uint8)
        for y in range(64, 448):
            for x in range(512):
                t = x / 511.0
                arr[y, x] = [
                    int(20 + 225 * t),
                    int(190 * (1 - abs(t - 0.35))),
                    int(215 * (1 - t) + 40),
                ]
        cover_png = base / "cover.png"
        Image.fromarray(arr).save(cover_png, "PNG")

        py_root = make_copy(base, "py", pcm, cover_png)
        rs_root = make_copy(base, "rs", pcm, cover_png)

        # 1. checks
        rc_rs, out_rs, err_rs = run_rs(rs_root, "checks")
        assert rc_rs == 0 and out_rs[0]["ok"] is True, (rc_rs, out_rs, err_rs)
        print("checks OK")

        # 2. info
        c_py, o_py, e_py = run_py(py_root, "info")
        c_rs, o_rs, e_rs = run_rs(rs_root, "info")
        assert c_py == 0 and c_rs == 0, (c_py, e_py, c_rs, e_rs)
        ip, ir = o_py[0], o_rs[0]
        assert fixture_settings(ip["settings"], py_root) == fixture_settings(ir["settings"], rs_root)
        for key in ("api", "visuals", "default", "quality", "qualities", "estimate", "problems", "badge_has_equalizer"):
            assert ip[key] == ir[key], f"info[{key}] mismatch:\nPY={ip[key]}\nRS={ir[key]}"
        assert len(ip["songs"]) == len(ir["songs"]) == 2
        for sp, sr in zip(ip["songs"], ir["songs"]):
            for key in ("title", "added", "done", "video", "look", "drops", "kept", "lyrics", "lyrics_stamp", "lyrics_checks", "lyrics_unmarked", "lyrics_on", "lyrics_style", "colors"):
                assert sp[key] == sr[key], f"song[{sp['title']}][{key}] mismatch: PY={sp[key]} RS={sr[key]}"
            assert abs(sp["seconds"] - sr["seconds"]) <= 0.02, (sp["seconds"], sr["seconds"])
        assert ir["free_bytes"] > 0
        timed = next(song for song in ir["songs"] if song["title"] == "Parity Wav")
        assert timed["lyrics_stamp"] == FIXED_NS and timed["lyrics_checks"] == 1, timed
        print(f"info OK ({len(ir['visuals'])} visuals, {len(ir['songs'])} songs)")

        # 3. settings
        per_song = {
            "drops": {"Parity Wav": [2.5]},
            "found_drops": {"Parity Wav": []},
            "lyrics_off": ["Parity Wav"],
            "lyrics_styles": {"Parity Wav": "rise"},
            "lyrics_no_parens": ["Parity Wav"],
            "colors": {"Parity Wav": {"hue": 20.0}},
        }
        for root in (py_root, rs_root):
            (root / "user.json").write_text(json.dumps(per_song), encoding="utf-8")
        previous = per_song
        for req, expect_code in [
            ({"react": {"camera": 0.5}}, 0),
            ({"video": {"encoder": "gpu"}}, 0),
            ({"look": {"badge_recolor": False, "cover_recolor": True}}, 0),
            ({"look": {"cover_recolor": "yes"}}, 2),
            ({"react": {"camera": 9}}, 2),
            ({"bogus": {"x": 1}}, 2),
            ({"output_dir": str(py_root / "songs" / "inside")}, 2),
            ({}, 0),
        ]:
            if "output_dir" in req:
                cp, op, _ = run_py(py_root, "settings", {"output_dir": str(py_root / "songs" / "inside")})
                cr, or_, _ = run_rs(rs_root, "settings", {"output_dir": str(rs_root / "songs" / "inside")})
            else:
                cp, op, _ = run_py(py_root, "settings", req)
                cr, or_, _ = run_rs(rs_root, "settings", req)
            assert cp == cr == expect_code, (req, cp, cr, op, or_)
            if expect_code == 0:
                assert fixture_settings(op[0]["settings"], py_root) == fixture_settings(or_[0]["settings"], rs_root), (req, op[0], or_[0])
            else:
                assert op[0]["event"] == or_[0]["event"] == "error", (req, op, or_)
            saved = [json.loads((root / "user.json").read_text(encoding="utf-8")) for root in (py_root, rs_root)]
            assert saved[0] == saved[1], saved
            assert all(saved[1].get(k) == v for k, v in per_song.items()), saved
            if expect_code:
                assert saved[1] == previous, saved
            previous = saved[1]
        assert previous == per_song
        print("settings OK")

        # 4. covers (cold + cached)
        py_cov = base / "py_covers"
        rs_cov = base / "rs_covers"
        for pass_name in ("cold", "cached"):
            cp, op, ep = run_py(py_root, "covers", {"out_dir": str(py_cov), "size": 160})
            cr, or_, er = run_rs(rs_root, "covers", {"out_dir": str(rs_cov), "size": 160})
            assert cp == cr == 0, (pass_name, cp, ep, cr, er)
            assert len(op) == len(or_) == 3
            assert [x.get("title") for x in op[:-1]] == [x.get("title") for x in or_[:-1]]
            assert op[-1] == or_[-1] == {"event": "end", "count": 2}
            for py_item, rs_item in zip(op[:-1], or_[:-1], strict=True):
                p = Path(rs_item["path"])
                with Image.open(py_item["path"]) as reference, Image.open(p) as actual:
                    assert reference.size == actual.size == (160, 160)
                    delta = np.abs(np.asarray(reference, dtype=np.int16) - np.asarray(actual, dtype=np.int16))
                    print(f"{p.stem} RGB error: mean={delta.mean():.3f}, max={delta.max()}")
                    assert delta.mean() < 0.25 and delta.max() <= 2, "cover differs from Python"
                for path in (p, p.with_suffix(".key")):
                    if pass_name == "cold":
                        os.utime(path, ns=(FIXED_NS, FIXED_NS))
                    else:
                        assert path.stat().st_mtime_ns == FIXED_NS, f"cache miss: {path.name}"
        print("covers OK (cold + cached)")

        # 5. audio
        py_wav = base / "py_clip.wav"
        rs_wav = base / "rs_clip.wav"
        cp, op, ep = run_py(py_root, "audio", {"song": "Parity Wav", "start": 1.0, "seconds": 3.5, "out": str(py_wav)})
        cr, or_, er = run_rs(rs_root, "audio", {"song": "Parity Wav", "start": 1.0, "seconds": 3.5, "out": str(rs_wav)})
        assert cp == cr == 0, (cp, ep, cr, er)
        for response, path in ((op, py_wav), (or_, rs_wav)):
            assert response == [{"path": str(path), "start": 1.0, "seconds": 3.5}], response
        assert probe_wav(py_wav) == probe_wav(rs_wav), (probe_wav(py_wav), probe_wav(rs_wav))
        with wave.open(str(py_wav)) as reference, wave.open(str(rs_wav)) as actual:
            assert reference.getparams() == actual.getparams()
            assert reference.readframes(reference.getnframes()) == actual.readframes(actual.getnframes())
        print(f"audio OK {probe_wav(rs_wav)}")

        # 6. colors (get on cover mp4, set valid, set invalid, clear)
        cp, op, ep = run_py(py_root, "colors", {"song": "Parity Cover"})
        cr, or_, er = run_rs(rs_root, "colors", {"song": "Parity Cover"})
        assert cp == cr == 0, (cp, ep, cr, er)
        col_py, col_rs = op[0], or_[0]
        assert col_py["emblem"] == col_rs["emblem"], (col_py["emblem"], col_rs["emblem"])
        assert col_py["palettes"] == col_rs["palettes"]
        assert col_py["lightness"] == col_rs["lightness"]
        assert col_py["colors"] == col_rs["colors"] is None
        max_diff = 0
        for hp, hr in zip(col_py["cover"], col_rs["cover"], strict=True):
            rp, gp, bp = hex_to_rgb(hp)
            rr, gr, br = hex_to_rgb(hr)
            max_diff = max(max_diff, abs(rp - rr), abs(gp - gr), abs(bp - br))
        print(f"colors cover stops: PY={col_py['cover']} RS={col_rs['cover']} (max_ch_diff={max_diff})")
        assert max_diff <= 2, f"cover hex diff too large: {max_diff}"

        good_set = {"from": "ember", "hue": 25.5, "vivid": 1.2, "stops": [None, None, "#112233", None, None]}
        cp, op, _ = run_py(py_root, "colors", {"song": "Parity Cover", "set": good_set})
        cr, or_, _ = run_rs(rs_root, "colors", {"song": "Parity Cover", "set": good_set})
        assert cp == cr == 0 and op[0]["colors"] == or_[0]["colors"], (op, or_)
        cp, op, _ = run_py(py_root, "colors", {"song": "Parity Cover", "set": {"hue": 999}})
        cr, or_, _ = run_rs(rs_root, "colors", {"song": "Parity Cover", "set": {"hue": 999}})
        assert cp == cr == 2 and op[0]["event"] == or_[0]["event"] == "error"
        cp, op, _ = run_py(py_root, "colors", {"song": "Parity Cover", "set": None})
        cr, or_, _ = run_rs(rs_root, "colors", {"song": "Parity Cover", "set": None})
        assert cp == cr == 0 and op[0]["colors"] == or_[0]["colors"] is None
        print("colors OK")

        # 7. encoders
        cp, op, ep = run_py(py_root, "encoders")
        cr, or_, er = run_rs(rs_root, "encoders")
        assert cp == cr == 0 and op[0] == or_[0], (op, or_, ep, er)
        print(f"encoders OK {or_[0]}")

        # A reset must preserve the damaged file in a backup.
        for root, run in ((py_root, run_py), (rs_root, run_rs)):
            user = root / "user.json"
            user.write_bytes(b'{"broken":')
            rc, reply, err = run(root, "settings", {})
            assert rc == 0, (reply, err)
            backups = list(root.glob("user.damaged-*.json"))
            assert len(backups) == 1 and backups[0].read_bytes() == b'{"broken":'
            assert json.loads(user.read_text(encoding="utf-8")) == {}
        print("damaged settings recovery OK")

        # A graphics card that cannot start the renderer is one of info's problems. A pass that does not compile stands in for it.
        said = []
        for root, run in ((py_root, run_py), (rs_root, run_rs)):
            (root / "shaders" / "post" / "down.glsl").write_text("#version 330 core\nvoid main(){ nothing(); }\n", encoding="utf-8")
            rc, reply, err = run(root, "info")
            assert rc == 0, (reply, err)
            (problem,) = reply[0]["problems"]
            said.append(problem.partition("Details: "))
        assert said[0][:2] == said[1][:2] and said[0][1], said
        assert all("nothing" in details for _, _, details in said), said
        print("graphics check OK")

    print("PHASE 1 PARITY PASSED")


if __name__ == "__main__":
    main()
