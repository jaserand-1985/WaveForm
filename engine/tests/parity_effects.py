"""Compare badge, mood and all 43 Voltage shader rows to stviz on temporary synthetic WAVs."""
import json
from pathlib import Path
import subprocess
import tempfile
from types import SimpleNamespace

import numpy as np
from PIL import Image

from parity_phase2 import REPO, analyze as A, write_song
from stviz import badge, gl, mood, voltage

EXE = REPO / "engine/target/debug/examples/effects.exe"


def stereo_song():
    """Alternating left/right notes and a quiet noise floor test note tracking and pan."""
    sr = A.SR
    x = np.random.default_rng(7).normal(0, 0.0008, (14 * sr + 111, 2))
    t = np.arange(int(sr * 0.44)) / sr
    for i in range(1, 27):
        j = i * sr // 2
        freq = [330, 493, 554, 740, 880][i % 5]
        note = np.sin(2*np.pi*freq*t) * np.exp(-t/0.29)
        kick = np.sin(2*np.pi*65*t) * np.exp(-t/0.04)
        x[j:j+len(t), i % 2] += 0.36 * note
        x[j:j+len(t), 1 - i % 2] += 0.08 * note
        x[j:j+len(t)] += 0.45 * kick[:, None]
    return x


def hidden_kicks():
    """Two references, a quieter copy, an unrelated note and a steady bass attack."""
    t = np.arange(7*A.SR)/A.SR
    x = 0.5*np.sin(2*np.pi*48*t)
    s = t[:int(0.18*A.SR)]
    kick = np.sin(2*np.pi*(60*s + 115*0.025*(1-np.exp(-s/0.025))))*np.exp(-s/0.049)
    for stamp, gain in [(1., 0.8), (1.5, 0.8), (2.23, 0.5)]:
        j = round(stamp*A.SR)
        x[j:j+len(s)] += gain*kick
    x[3*A.SR:3*A.SR+len(s)] += 0.6*np.sin(2*np.pi*208*s)*np.exp(-s/0.05)
    x[4*A.SR:] = np.sin(2*np.pi*62*t[4*A.SR:])
    return np.stack([x, x], 1) * 0.75


def check_recovery_guards(proc, heard, rows, fps):
    """A single reference cannot promote an attack. A main drop protects a held note."""
    for hits, pins, times in [(rows[1:], [], [1.5]), (rows, [4.], [1., 1.5, 2.23, 4.])]:
        f = A.project(heard, A.drop_part(heard, pins), fps)
        request = {"fps": fps, "config": {"drops": {"Recovery": pins}}, "rows": hits.tolist()}
        proc.stdin.write(json.dumps(request) + "\n")
        proc.stdin.flush()
        got = json.loads(proc.stdout.readline())
        weights = badge.kick_weights(f, hits)
        np.testing.assert_allclose(np.flatnonzero(weights > 0.20)/fps, times, atol=1/fps)
        np.testing.assert_allclose(got["badge"]["weights"], weights, atol=2e-4, rtol=0)
        np.testing.assert_allclose(got["measures"]["drops"], sum(b-a for a, b in f.drops)/f.duration, atol=2e-5)


def check(root, name, pcm, rates, pins=None):
    path = root / f"{name}.wav"
    write_song(path, pcm)
    cover = root / "art.png"
    art = Image.fromarray(np.random.default_rng(10).integers(0, 192, (113, 151, 3), dtype=np.uint8))
    art.save(cover)
    h = A.listen(A.decode(str(path)))
    part = A.drop_part(h, pins)
    with subprocess.Popen([EXE, path, cover], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True) as proc:
        try:
            for fps in rates:
                f = A.project(h, part, fps)
                measures = mood.measure(f, art)
                place = mood.place(measures)
                gain, soft = gl.song_gain(place), gl.song_soft(place)
                table = gl.hit_table(f, gain, soft)
                request = {"fps": fps, "config": {"drops": {name: pins}}, "voltage": True}
                if name == "Recovery":
                    table = np.zeros((3, 8), np.float32)
                    table[:, 0] = [fps, round(1.5*fps), 4*fps]
                    table[:, 5] = [0.8, 0.8, 0.9]
                    request["rows"] = table.tolist()
                proc.stdin.write(json.dumps(request) + "\n")
                proc.stdin.flush()
                motion, weights = badge.motion(f, table)
                data = json.loads(proc.stdout.readline())
                print(name, fps, "mood", place, "badge attacks", np.count_nonzero(weights), flush=True)
                for key, expected in measures.items():
                    np.testing.assert_allclose(data["measures"][key], expected, rtol=0, atol=2e-5, err_msg=key)
                np.testing.assert_array_equal(data["mood"], place)
                np.testing.assert_allclose([data["song"], data["soft"]], [gain, soft], atol=1e-6, rtol=0)
                np.testing.assert_array_equal(np.flatnonzero(data["badge"]["weights"]), np.flatnonzero(weights))
                np.testing.assert_allclose(data["badge"]["weights"], weights, atol=2e-4, rtol=0)
                np.testing.assert_allclose(data["badge"]["motion"], motion, atol=2e-5, rtol=0)
                if name == "Recovery":
                    np.testing.assert_allclose(np.flatnonzero(weights > 0.20)/fps, [1., 1.5, 2.23], atol=1/fps)
                    check_recovery_guards(proc, h, table, fps)
                else:
                    engine = SimpleNamespace(song=gain, soft=soft, hit_soft=0., ring_soft=0., ring_hold=0., _hitc=None)
                    radius = [gl.disc_radius(1., 1., gl.Engine.scalars(engine, f, i)) for i in range(f.n)]
                    np.testing.assert_allclose(data["radius"], radius, rtol=0, atol=2e-5)
                expected = voltage.timeline(f, weights)
                native = np.array(data["voltage"], dtype=np.float32).reshape(f.n, voltage.ROWS, 4)
                assert np.isfinite(native).all()
                print(f"Voltage max error {np.abs(native - expected).max():.5g}")
                np.testing.assert_allclose(native, expected, rtol=0, atol=2e-5)
                # Strike IDs and lifetimes must line up on the exact same frames.
                np.testing.assert_array_equal(native[:, 4:16, 0], expected[:, 4:16, 0])
                np.testing.assert_array_equal(native[:, 28:38, 0], expected[:, 28:38, 0])
                if name == "Stereo":
                    active = native[:, 38:, 1] > 0
                    pan = native[:, 38:, 3][active] % 1
                    assert (pan < 0.3).any() and (pan > 0.7).any()
                if name == "Silent":
                    assert not native[:, 4:].any()
        finally:
            proc.stdin.close()
        assert proc.wait() == 0


def main():
    with tempfile.TemporaryDirectory() as td:
        root = Path(td).resolve()
        check(root, "Recovery", hidden_kicks(), (30, 60), [])
        check(root, "Stereo", stereo_song(), (60, 30, 24, 25, 50), [3.55, "8.3 soft"])
        check(root, "Synthetic", A.synth_song(), (60, 30))
        check(root, "Silent", np.zeros((7*A.SR, 2)), (30,), [])
    print("EFFECTS PARITY PASSED")


if __name__ == "__main__":
    main()
