"""Compare native 60 Hz analysis and drop editing to the Python engine on private temp fixtures."""
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile
import wave

import numpy as np

from parity_phase1 import REPO, run_py, run_rs
from stviz import analyze

EXE = REPO / "engine/target/debug/examples/levels.exe"


def compare_grid(native, grid):
    if grid is None:
        assert native is None
        return
    period, phase, step = native
    np.testing.assert_allclose([period, step], [grid[0], grid[2]], atol=1e-5, rtol=0)
    assert abs((phase - grid[1] + step/2) % step - step/2) < 1e-5, (native, grid)


def compare_map(native, beats):
    compare_grid(native["grid"], beats.grid)
    pieces = beats.pieces or []
    assert len(native["pieces"]) == len(pieces)
    assert abs(native["start"] - beats.start) < 1e-5
    for actual, expected in zip(native["pieces"], pieces):
        compare_grid(actual, None if expected is None else expected[1:])


def compare_moving_beats():
    ticks = [*range(0, 1800, 30), *range(1800, 3600, 24), *range(4800, 6600, 27)]
    hits = np.array([[t, 1.1, 0, 0] for t in ticks], np.float32)
    beats = analyze.beat_map(hits, 60)
    assert beats.pieces and beats.offset(70) is None
    data = subprocess.check_output([EXE, "--beats"], input=json.dumps(hits.tolist()).encode())
    native = json.loads(data)
    compare_map(native["map"], beats)
    offsets = beats.offset(np.arange(481) / 4 + 0.013)
    np.testing.assert_allclose(np.array(native["offsets"], dtype=float), offsets, rtol=0, atol=1e-5, equal_nan=True)
    print(f"Tempo changes and silence matched across {len(beats.pieces)} windows and {len(offsets)} offsets")


def write_song(path, pcm):
    with wave.open(str(path), "wb") as stream:
        stream.setnchannels(2)
        stream.setsampwidth(2)
        stream.setframerate(analyze.SR)
        stream.writeframes((np.clip(pcm, -1, 1) * 32767).astype("<i2").tobytes())


def compare_levels(path, trim):
    heard = analyze.listen(analyze.decode(str(path)), trim)
    raw = subprocess.check_output([EXE, path, "trim" if trim else "full"])
    native = json.loads(raw)
    fine = np.array(native["hits"]).reshape(-1, 6)
    fine = fine[analyze.frames_at(fine[:, 0], analyze.FINE, analyze.RATE) < heard.n_out]
    np.testing.assert_array_equal(fine[:, 0], heard.hits[:, 0])
    np.testing.assert_allclose(fine[:, 1:], heard.hits[:, 1:], rtol=0, atol=0.002)
    beats = analyze.beat_map(heard.drums, analyze.RATE)
    compare_map(native["beats"], beats)
    grid = beats.grid
    for key, expected, columns in (("drums", heard.drums, 4), ("high", heard.onsets, 2)):
        rows = np.array(native["events"][key]).reshape(-1, columns)
        if key == "high":
            rows = rows[rows[:, 0] < heard.n_out]
        np.testing.assert_array_equal(rows[:, 0], expected[:, 0], err_msg=key)
        np.testing.assert_allclose(rows[:, 1:], expected[:, 1:], rtol=0, atol=1e-4, err_msg=key)
    assert native["last_ms"] == round(analyze.last_start(heard) * 1000)
    errors = {}
    for key in ("level", "bass", "mid", "high"):
        np.testing.assert_allclose(native[key], heard.s[key], rtol=0, atol=2e-4, err_msg=key)
        errors[key] = np.max(np.abs(np.array(native[key]) - heard.s[key]))
    print(f"{path.stem} trim={trim}: {heard.n_out} ticks, {len(heard.drums)} drums, grid={grid}, maximum curve error {max(errors.values()):.2g}", flush=True)
    return analyze.last_start(heard)


def main():
    compare_moving_beats()
    with tempfile.TemporaryDirectory() as td:
        root = Path(td).resolve()
        songs = root / "songs"
        songs.mkdir()
        for folder in ("stviz", "assets", "shaders"):
            shutil.copytree(REPO / folder, root / folder, ignore=shutil.ignore_patterns("__pycache__"))
        shutil.copyfile(REPO / "palettes.json", root / "palettes.json")
        config, count = re.subn(r"^songs_dir\s*=.*$", lambda _: "songs_dir = " + json.dumps(str(songs)),
                                (REPO / "config.toml").read_text(encoding="utf8"), flags=re.M)
        assert count == 1
        config, count = re.subn(r"^\[drops\].*$", '[drops]\nShort = [1.5]', config, flags=re.M)
        assert count == 1
        (root / "config.toml").write_text(config, encoding="utf8")
        full_song = songs / "Synthetic.wav"
        reference = analyze.synth_song()
        write_song(full_song, reference)
        compare_levels(full_song, True)
        short = songs / "Short.wav"
        pcm = np.concatenate([reference[:3 * analyze.SR], np.zeros((4 * analyze.SR + 17, 2), np.float32)])
        write_song(short, pcm)
        last = compare_levels(short, True)
        compare_levels(short, False)
        silence = songs / "Silence.wav"
        write_song(silence, np.zeros((4 * analyze.SR, 2)))
        compare_levels(silence, True)

        snapshot = [{"t":1.0,"tick":60,"end":120,"next":None}]
        stamp = f"{short.stat().st_size}:{short.stat().st_mtime_ns}"
        requests = [
            ({"drops":["2.125 soft", 1], "kept":snapshot, "file":stamp}, 0),
            ({"drops":[1], "kept":snapshot, "file":"replaced"}, 0),
            ({"drops":[last]}, 0), ({"drops":[last + .001]}, 2),
            ({"drops":[False]}, 2), ({"drops":[]}, 0), ({"drops":None}, 0)
        ]
        user = root / "user.json"
        state = {"lyrics_off": ["Short"], "drops":{"Other":[1.25]}}
        for fields, code in requests:
            outputs = []
            for run in (run_py, run_rs):
                user.write_text(json.dumps(state), encoding="utf8")
                status, lines, err = run(root, "drops", {"song":"Short", **fields})
                assert status == code, (fields, status, lines, err)
                outputs.append((lines, json.loads(user.read_text(encoding="utf8"))))
            assert outputs[0] == outputs[1], (fields, outputs)
            if fields["drops"] is None:
                reply = outputs[1][0][0]
                assert reply["source"] == "config" and reply["pinned"] == [1.5]
            if code:
                assert outputs[1][1] == state
            state = outputs[1][1]
        assert state == {"lyrics_off":["Short"], "drops":{"Other":[1.25]}}
        cache, = (root / ".cache/analysis-rs").glob("last-*.json")
        old_ns = 1_750_000_000_000_000_000
        os.utime(cache, ns=(old_ns, old_ns))
        edit = {"song": "Short", "drops": [last]}
        assert run_rs(root, "drops", edit)[0] == 0
        assert cache.stat().st_mtime_ns == old_ns
        write_song(short, reference[:2 * analyze.SR])
        for run in (run_rs, run_py):
            rc, reply, _ = run(root, "drops", edit)
            assert rc == 2 and "outside the song" in reply[0]["message"]
        assert len(list(cache.parent.glob("last-*.json"))) == 2
        print("Level and drop editing parity passed")


if __name__ == "__main__":
    main()
