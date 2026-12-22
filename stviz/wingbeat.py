"""When Phoenix beats its wings (shaders/scenes/phoenix.glsl), worked out once a song from its kicks.

A wing that is thrown down on a kick has to be up again when the next one comes, so each beat must know how long it
has. That is what a shader cannot see. strokes() writes a song's beats down as (start, how long until the next,
weight): one on every kick, the heavier of two that come closer together than APART, and slow ones of its own (IDLE)
where the kicks leave the bird more than GLIDE seconds. at() gives a frame the newest ROWS of them, so the fire it
trails can also ask where the wing was a moment ago. engine/src/wingbeat.rs is the same for the app.
"""
from __future__ import annotations

import math

import numpy as np

ROWS = 12                       # u_strokes: more than the trails reach back (stroke starts are at least APART apart)
APART, GLIDE = 0.30, 1.9        # seconds between two beats: at least, at most
LIGHT, IDLE = 0.2, 0.3          # a kick lighter than this moves no wing; what a beat of its own weighs


def strokes(table: np.ndarray, fps: int, seconds: float) -> np.ndarray:
    """[n, 3] float64: start, how long until the next, weight 0..1. table: gl.hit_table's rows."""
    kicks = [(float(r[0]) / fps, min(float(r[5]), 1.0)) for r in table if r[5] >= LIGHT]
    kept: list[tuple[float, float]] = []
    # the heaviest first, in steps of an eighth, so that two all but equal ones are the earlier one's in either engine
    for t, w in sorted(kicks, key=lambda k: (-math.floor(k[1] * 8 + 0.5), k[0])):
        if all(abs(t - other) > APART - 1e-6 for other, _ in kept):
            kept.append((t, w))
    kept.sort()
    if not kept or kept[0][0] > APART:
        kept.insert(0, (0.0, IDLE))
    rows = []
    for (t, w), end in zip(kept, [k[0] for k in kept[1:]] + [max(seconds, kept[-1][0] + APART)]):
        pieces = max(math.ceil((end - t) / GLIDE - 1e-6), 1)
        rows += [(t + k * (end - t) / pieces, (end - t) / pieces, IDLE if k else w) for k in range(pieces)]
    return np.array(rows, np.float64)


def at(beats: np.ndarray, seconds: float) -> np.ndarray:
    """[ROWS, 4] float32, newest first: seconds since the beat began, how long it lasts, its weight, 0."""
    out = np.tile(np.float32([99.0, 1.0, 0.0, 0.0]), (ROWS, 1))
    k = int(np.searchsorted(beats[:, 0], seconds + 1e-6, side="right"))
    for row, (t, lasts, w) in zip(out, beats[max(k - ROWS, 0):k][::-1]):
        row[:3] = max(seconds - t, 0.0), lasts, w
    return out
