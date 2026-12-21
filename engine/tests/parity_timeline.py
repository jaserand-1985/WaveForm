"""Compare complete timeline responses in a disposable, isolated song library."""
import json
import re
import shutil
import tempfile
from pathlib import Path

import numpy as np

from parity_phase1 import REPO, run_py, run_rs
from parity_phase2 import analyze, write_song


def transition(kind):
    """WAV versions of the return and lift cases in tests/acceptance.py."""
    sr = analyze.SR
    t = np.arange(58 * sr) / sr
    beat = t % 0.5
    kick = np.sin(2 * np.pi * 60 * beat) * np.exp(-beat / 0.04) * (beat < 0.3) * (t >= 1)
    x = kick + 0.3 * np.sin(2 * np.pi * 440 * t)
    if kind == "Lift":
        up = t >= 32
        hiss = 0.05 * np.random.default_rng(0).standard_normal(len(t)) * up
        x += 0.35 * np.sin(2 * np.pi * 70 * t) * np.where(up, 0.7, 1.0)
        x = (x + np.convolve(hiss, [1, -1], "same")) * np.where(up, 1.18, 1.0)
    else:
        x += 0.25 * np.sin(2 * np.pi * 45 * t)
        x[(t >= (30.75 if kind == "Break" else 31.5)) & (t < 32)] *= 0.001
    x *= np.where((t >= 20) & (t < 44), 0.5, 0.06)
    x[t >= 52] = 0
    return np.stack([x, x], 1)


def compare(root, title, points=None):
    request = {"song": title}
    if points is not None:
        request["points"] = points
    responses = []
    for run in (run_py, run_rs):
        status, lines, err = run(root, "timeline", request)
        assert status == 0 and len(lines) == 1, (run.__name__, status, lines, err)
        responses.append(lines[0])
    py, rs = responses
    print(title, "reference", py["found"], "hits", len(py["hits"]), "points", len(py["level"]), flush=True)
    assert py.keys() == rs.keys()
    for key in py.keys() - {"hits", "level"}:
        assert py[key] == rs[key], (key, py[key], rs[key])
    np.testing.assert_array_equal(rs["hits"], py["hits"])
    np.testing.assert_allclose(rs["level"], py["level"], rtol=0, atol=0.001001)
    print("Matched", title, "max peak error", np.max(np.abs(np.subtract(rs["level"], py["level"]))), flush=True)
    return rs


def main():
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
        config, count = re.subn(r"^\[drops\].*$", '[drops]\nSynthetic = [2.5]', config, flags=re.M)
        assert count == 1
        (root / "config.toml").write_text(config, encoding="utf8")
        audio = analyze.synth_song()
        sr = analyze.SR
        song = songs / "Synthetic.wav"
        write_song(song, audio)
        first = compare(root, "Synthetic")
        assert first["found"] and first["found"][0]["main"] and first["source"] == "config"
        cache, = (root / ".cache/analysis-rs").glob("timeline-*.json")
        stamp = cache.stat().st_mtime_ns
        accepted = {"song": "Synthetic", "file": first["file"], "kept": first["found"],
                    "drops": [d["t"] if d["main"] else f'{d["t"]} soft' for d in first["found"]]}
        assert run_rs(root, "drops", accepted)[0] == 0
        edited = compare(root, "synthetic", 5000)
        assert edited["kept"] and edited["source"] == "app" and first["found"] == edited["found"]
        assert cache.stat().st_mtime_ns == stamp
        write_song(song, np.zeros((sr * 4, 2)))
        silent = compare(root, "Synthetic", 5)
        assert silent["kept"] is None and not silent["hits"] and not silent["found"]
        assert len(list(cache.parent.glob("timeline-*.json"))) == 2
        # A short break inside a loud section followed by a second independent arrival.
        medley = np.concatenate([audio[:40*sr], audio[10*sr:]])
        medley[29*sr:31*sr] = 0
        write_song(songs / "Return.wav", medley)
        result = compare(root, "Return", 2400)
        assert len(result["found"]) >= 2
        assert any(not d["main"] for d in result["found"])
        for kind, reason in (("Break", "A return inside a drop: soft or none"),
                             ("Lift", "A lift inside a drop: soft or none"), ("Dip", None)):
            write_song(songs / f"{kind}.wav", transition(kind))
            found = compare(root, kind)["found"]
            assert [d["main"] for d in found] == ([True, False] if reason else [True])
            if reason:
                assert found[1]["reason"] == reason
        for run in (run_py, run_rs):
            rc, lines, _ = run(root, "timeline", {"song": "Missing"})
            assert rc == 2 and lines[0]["message"] == 'no song called "Missing"'
        print("TIMELINE PARITY PASSED")


if __name__ == "__main__":
    main()
