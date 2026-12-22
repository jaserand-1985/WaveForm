"""What Heartwood's tree remembers (shaders/scenes/heartwood.glsl), worked out once a song.

A shader sees one frame and the last 4.27 s of sound. The tree has to know the whole song so far, because each of its
blossoms is a note that was played and stays on it. So the song is written down here, measured in growth, not in
seconds: grown() says how far the tree has grown at each tick (0 at the first, 1 at the last; loud music grows it
faster), and rings() how loud each band was while it grew through each of ROWS equal steps, like a tree's rings.

Both are made on the analysis' own ticks (RATE, 60 a second), so every frame rate shows the same tree, and a still or
a seek has the whole of it. engine/src/growth.rs is the same for the app.
"""
from __future__ import annotations

import numpy as np

from .analyze import N_BANDS, RATE, Features, frame_at

ROWS, COLS = 256, 32      # u_rings: steps of growth, and bands (each the mean of four of the spectrum's)
REST = 0.35               # how fast it grows in silence, against the song's own average


def grown(spec: np.ndarray) -> np.ndarray:
    """[ticks] float64, 0..1, never falling: how far the tree has grown at each tick."""
    level = spec.mean(axis=1, dtype=np.float64)
    total = np.concatenate([[0.0], np.cumsum(level)])
    n, half = len(level), RATE // 2                             # the level of the second around each tick: it swells, it does not twitch
    lo, hi = np.maximum(np.arange(n) - half, 0), np.minimum(np.arange(n) + half, n)
    pace = (total[hi] - total[lo]) / (hi - lo) + REST * total[-1] / n + 1e-4
    out = np.cumsum(pace)
    return (out - out[0]) / max(out[-1] - out[0], 1e-9)


def rings(spec: np.ndarray, g: np.ndarray) -> np.ndarray:
    """[ROWS, COLS] uint8: the loudest each band was in each step of growth. A step no tick falls in has the next one's."""
    wide = spec.reshape(len(spec), COLS, N_BANDS // COLS).mean(axis=2, dtype=np.float64)
    out = np.zeros((ROWS, COLS))
    at = np.searchsorted(g, np.arange(ROWS + 1) / ROWS)         # the first tick of each step
    for k in range(ROWS):
        a = min(int(at[k]), len(spec) - 1)
        out[k] = wide[a:max(int(at[k + 1]), a + 1)].max(axis=0)
    return (np.clip(out, 0.0, 1.0) * 255.0 + 0.5).astype(np.uint8)


class Growth:
    """One song's tree: rings for u_rings, at() for u_grown."""

    def __init__(self, f: Features):
        self.grown = grown(f.spec)
        self.rings = rings(f.spec, self.grown)

    def at(self, i: int, fps: int) -> float:
        return float(self.grown[min(frame_at(i, fps, RATE), len(self.grown) - 1)])
