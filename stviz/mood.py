"""How a song feels, so the look picker can give it a scene that fits (looks.choose).

Two numbers, both 0..1 and relative to the channel's own catalogue:
- energy, calm .. intense: kicks and hits per second, how much of the song is drops, loudness
  (the analysis' energy curve).
- brightness, dark .. bright: how light the album cover is, and the tone of the mix (where its
  spectrum's centre of weight sits).

Each scene has the same two numbers in its meta ("mood"); the picker looks for the nearest one.
"""
from __future__ import annotations

import math

import numpy as np

from .analyze import RATE, SR, Features
from .cover import oklab

# Mean and spread of each measure over the 38 songs of December 2026, and the spread of the two
# weighted sums below over the same songs. New songs are placed against this yardstick, so
# "calm" keeps meaning the same thing as the catalogue grows. Measured from a 60 fps analysis,
# the upload rate: onset detection finds more kicks at 60 than at 30, so a 30 fps draft reads calmer.
_REF = {"kick": (2.286, 0.471), "hit": (1.855, 0.301), "drops": (0.415, 0.117), "energy": (0.623, 0.067),
        "tone": (625.0, 85.0), "cover": (0.396, 0.156)}
_SPREAD = (0.647, 0.687)


def _per_second(x: np.ndarray, fps: int, threshold: float = 0.3) -> float:
    """Peaks above threshold per second, counted at 30 frames per second whatever the render rate:
    _REF was measured that way, and at 60 fps one hit's envelope can show two peaks."""
    k = max(1, round(fps / 30))
    x = x[: len(x) // k * k].reshape(-1, k).max(axis=1)
    p = (x[1:-1] > threshold) & (x[1:-1] >= x[:-2]) & (x[1:-1] > x[2:])
    return float(p.sum()) / (len(x) * k / fps)


def _tone(f: Features) -> float:
    """Spectral centroid (Hz) of the long-term average spectrum, from 300 windows of the song."""
    mono, n = f._pcm.mean(axis=1), 8192
    lo, hi = SR * 5, max(SR * 5 + 1, len(mono) - n - SR * 5)
    win = np.hanning(n)
    P = np.mean([np.abs(np.fft.rfft(mono[s:s + n] * win)) ** 2
                 for s in np.random.default_rng(0).integers(lo, hi, 300)], axis=0)
    fr = np.fft.rfftfreq(n, 1 / SR)
    band = (fr > 20) & (fr < 16000)
    return float((fr[band] * P[band]).sum() / max(P[band].sum(), 1e-12))


def measure(f: Features, cover_img) -> dict:
    """The raw measures behind place(), kept in the sidecar so _REF can be re-tuned later. Measured on the analysis' own
    60 frames a second whatever the video's (Features.at): a draft's song has the mood its upload has."""
    f = f.at(RATE) if hasattr(f, "at") else f
    px = np.asarray(cover_img.convert("RGB").resize((96, 96)), np.float64).reshape(-1, 3) / 255
    return {"kick": _per_second(f.s["kick"], f.fps), "hit": _per_second(f.s["hit"], f.fps),
            "drops": sum(b - a for a, b in f.drops) / f.duration, "energy": float(f.s["energy"].mean()),
            "tone": _tone(f), "cover": float(oklab(px ** 2.2)[:, 0].mean())}


def place(m: dict) -> tuple[float, float]:
    """(energy, brightness), each 0..1: 0.5 is the catalogue's middle."""
    z = {k: (m[k] - mu) / sd for k, (mu, sd) in _REF.items()}
    e = 0.35 * z["kick"] + 0.2 * z["hit"] + 0.25 * z["drops"] + 0.2 * z["energy"]
    b = 0.6 * z["cover"] + 0.4 * z["tone"]
    cdf = lambda x: 0.5 * (1.0 + math.erf(x / math.sqrt(2.0)))
    return round(cdf(e / _SPREAD[0]), 3), round(cdf(b / _SPREAD[1]), 3)
