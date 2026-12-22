"""Compare native event projection and renderer inputs with stviz on synthetic audio."""
import json
from pathlib import Path
import subprocess
import tempfile
from types import SimpleNamespace

import numpy as np

from parity_phase2 import REPO, analyze as A, write_song
from stviz import gl, preview

EXE = REPO / "engine/target/debug/examples/project.exe"
RATES = (24, 25, 30, 50, 60)


def scene_inputs(f, style, samples):
    """Run Python's soft-rise logic, intercepting the values before GPU drawing."""
    song = style.get("song", 1.)
    def scalars(f, i):
        values = f.scalars(i)
        values["big"] = song * gl.hit_gain(values["energy"], values["drop"])
        return values

    texture = SimpleNamespace(write=lambda _: None, build_mipmaps=lambda: None)
    engine = SimpleNamespace(song=song, spec=texture, wave=texture, scalars=scalars, react={},
                             layout=(0., 1.), badge_light=0, _disc_uniforms=lambda *_: {},
                             _draw=lambda *_: True, _finish=lambda a, b, mix, post, u, *_: u)
    scene = SimpleNamespace(discharge=None, remembers=False, flies=False, meta=style, kick_light=1., post=gl.POST, feedback=False)
    for i in samples:
        u = gl.Engine.frame(engine, f, i, scene, pal=None, seed=0.)
        yield [u[k] for k in ("impact", "drop", "build", "big")]


def compare(native, f, part, style, samples):
    rs = native["frames"]
    assert (rs["fps"], rs["n"]) == (f.fps, f.n)
    assert [(e["start"], e["end"]) for e in native["exact"]] == part["exact"]
    assert [tuple(e) for e in rs["events"]] == f.events, (rs["events"], f.events)
    np.testing.assert_array_equal(rs["ticks"], f.hit_ticks)
    hits = np.array(rs["hits"]).reshape(-1, 6)
    np.testing.assert_array_equal(hits[:, 0], f.hits[:, 0])
    np.testing.assert_allclose(hits[:, 1:], f.hits[:, 1:], atol=0.002, rtol=0)
    assert set(rs["scalars"]) == set(f.s)
    for key, expected in f.s.items():
        tol = 1e-7 if key in ("impact", "drop", "build") else 2e-4
        np.testing.assert_allclose(rs["scalars"][key], expected, atol=tol, rtol=0, err_msg=key)
    np.testing.assert_allclose(native["mix"], A.drop_mix(f), atol=1e-7, rtol=0)
    np.testing.assert_allclose(native["whole"], A.whole_drops(f), atol=1e-7, rtol=0)
    song = style.get("song", 1.)
    table = gl.hit_table(f, song, style.get("soft", 0), style.get("ring_soft", 0))
    rows = np.array(native["table"]).reshape(-1, 8)
    np.testing.assert_array_equal(rows[:, 0], table[:, 0])
    np.testing.assert_allclose(rows, table, atol=2e-4, rtol=0, err_msg="hit table")
    np.testing.assert_allclose(native["push"], gl.kick_push(table, f, song), atol=2e-4, rtol=0)
    assert list(rows[rows[:, 2] > 0, 0]) == [a for a, _, main in f.events if main]
    for a, _, _ in f.events:
        assert rs["scalars"]["impact"][a] == 1
    expected = [gl.hits_at(table, i, f.fps, style.get("ring_hold", 0)) for i in samples]
    for j, key in enumerate(("kick", "rings", "zoom")):
        np.testing.assert_allclose([s[key] for s in native["samples"]], [e[j] for e in expected],
                                   atol=2e-4, rtol=0, err_msg=key)
    np.testing.assert_allclose(np.array(native["scene"])[samples], list(scene_inputs(f, style, samples)),
                               atol=2e-4, rtol=0, err_msg="scene inputs")


def cases(song, heard):
    own = A.drop_part(heard)["found"]
    saved = [x["t"] if x["main"] else f'{x["t"]} soft' for x in own]
    pair = [{"t": 20, "tick": 1200, "end": 1700, "next": 1805},
            {"t": 30.083, "tick": 1805, "end": 2400, "next": None}]
    last = A.last_start(heard)
    style = dict(song=0.73, soft=0.25, ring_soft=0.8, ring_hold=6., soft_rise=0.4)
    for label, pins, kept in [
        ("automatic", None, []), ("accepted", saved, own), ("off", None, []), ("empty", [], []),
        ("kept", [20, "30.083 soft"], pair), ("typed", [20, "30.083 soft"], pair[:1]),
        ("edited", [20, "25 soft", 30.083], pair), ("replaced", [20, "30.083 soft"], pair),
        ("clashes", ["30.01 soft", 30, 30.05, "35 soft", 45.25], []),
        ("overlap", [1 + i / 10 for i in range(10)] + ["2.4 soft"], []),
        ("limits", [0.001, last, last + 0.001], []),
    ]:
        stamp = "old" if label == "replaced" else preview.file_id(str(song))
        cfg = {"timing": {"drops": label != "off"}, "drops": {song.stem: pins},
               "found_drops": {song.stem: {"file": stamp, "rate": 60, "drops": kept}}}
        refs = preview.kept_drops(str(song), cfg, pins)
        part = A.drop_part(heard, pins, label != "off", kept=refs)
        yield label, cfg, part, (style if label in ("kept", "clashes", "edited", "overlap") else {})


def run(song, selected=None):
    heard = A.listen(A.decode(str(song)))
    automatic = {}
    with subprocess.Popen([EXE, song], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True) as process:
        try:
            for label, cfg, part, style in cases(song, heard):
                if selected and label not in selected:
                    continue
                for fps in RATES:
                    f = A.project(heard, part, fps)
                    indices = {0, f.n - 1, fps, fps + 1, 2 * fps}
                    for a, b, _ in f.events:
                        indices.update([a - 1, a, a + 1, a + fps // 5, a + fps, a + 4 * fps, b - 1, b])
                        indices.update(a + int(2.2 * fps) + d for d in (-1, 0, 1))
                        indices.update(a + 6 * fps + d for d in (-1, 0, 1))
                    samples = sorted(i for i in indices if 0 <= i < f.n)
                    request = dict(fps=fps, config=cfg, style=style, samples=samples)
                    process.stdin.write(json.dumps(request) + "\n")
                    process.stdin.flush()
                    native = json.loads(process.stdout.readline())
                    try:
                        compare(native, f, part, style, samples)
                    except AssertionError:
                        print("Mismatch", label, fps, flush=True)
                        raise
                    if label == "automatic":
                        automatic[fps] = native
                    if label == "accepted" and fps in automatic:
                        assert native == automatic[fps]
                    if fps == 30 and label in ("kept", "typed", "replaced"):
                        assert native["frames"]["events"][1][0] == (903 if label == "kept" else 902)
                print(label, "passed at", RATES, flush=True)
        finally:
            process.stdin.close()
        assert process.wait() == 0


def main():
    with tempfile.TemporaryDirectory() as td:
        song = Path(td).resolve() / "Projection.wav"
        write_song(song, A.synth_song())
        run(song)
        write_song(song, np.zeros((5 * A.SR, 2)))
        run(song, {"limits", "empty"})
        # A run of quick kicks followed by high-band transients, on a partial final tick.
        audio = np.zeros(10 * A.SR + 113, dtype=np.float32)
        t = np.arange(A.SR // 10) / A.SR
        for i, amp in enumerate([0.8, 0.15, 0.55, 0.18, 0.72, 0.32, 0.23, 0.5]):
            start = A.SR + i * len(t)
            audio[start:start+len(t)] = amp * np.sin(2*np.pi*65*t) * np.exp(-t/0.018)
        noise = np.random.default_rng(123).standard_normal(len(t))
        for i in range(4, 9):
            audio[i*A.SR:i*A.SR+len(t)] = 0.1 * noise * np.exp(-t/0.01)
        write_song(song, np.stack([audio, audio], 1))
        run(song, {"overlap", "empty"})
        print("PROJECTION PARITY PASSED")


if __name__ == "__main__":
    main()
