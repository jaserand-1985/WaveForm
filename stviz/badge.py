"""Motion of the badge in loud passages. Bass sets its resting size, kicks move it from there.

Built once per song from the same analysis as the picture. Extra matches belong only to the
badge. They never move a drop, add a ring, flash the lights or push the camera.
"""
from __future__ import annotations

import numpy as np

from .analyze import FINE, SR, Features, _band, _env, _locmax


def _punch(f: Features) -> tuple[np.ndarray, np.ndarray, np.ndarray]:
    """The 90-250 Hz body of a kick at 1200 Hz and 10 ms power curves at 240 Hz.

    The oscilloscope already has low-passed mono, including 4096 samples of padding
    at each end. A box average before decimation further suppresses high frequencies.
    """
    rate = FINE * 5
    step = SR // rate
    samples = f._lp[4096:4096 + f.n * (SR // f.fps)]
    mono = samples[:len(samples) // step * step].reshape(-1, step).mean(axis=1, dtype=np.float32)
    n = 1 << (len(mono) - 1).bit_length()
    band = _band(np.fft.rfftfreq(n, 1 / rate), 90, 30, 250, 100)
    wave = np.fft.irfft(np.fft.rfft(mono, n) * band, n)[:len(mono)]

    def level(x):
        power = np.convolve(x * x, np.ones(12) / 12, "same")[::5]
        return 10 * np.log10(power + 1e-14)

    return wave, level(wave), level(mono)


def _recover(f: Features, weights: np.ndarray, known: np.ndarray, wave: np.ndarray, db: np.ndarray) -> None:
    """Find quieter repetitions of the song's own kicks, even between beats.

    A held bass can hide the low-end jump, and there may be no click at all.
    Compare the shape of each short, prominent punch with two or more separate
    known kicks. A beat position or a peak in the bass alone is insufficient.
    """
    if np.count_nonzero(weights >= 0.60) < 2:
        return
    floor = np.percentile(db, 98) - 9.0
    peaks = _locmax(db - floor, round(0.06 * FINE))
    peaks = peaks[(peaks > 15) & (peaks + 33 < len(db))]
    # At 240 Hz, compare the crest with 30-63 ms before and 63-138 ms after.
    rise = db[peaks] - np.median(db[peaks[:, None] + np.arange(-15, -6)], axis=1)
    fall = db[peaks] - np.median(db[peaks[:, None] + np.arange(15, 34)], axis=1)
    keep = (rise >= 9) & (fall >= 6)
    peaks, rise, fall = peaks[keep], rise[keep], fall[keep]
    # The crest follows the attack by about 17 ms. Leave existing hits at their
    # measured times and never put another pulse in the detector's 60 ms gap.
    pos = np.rint((peaks - 4) * f.fps / FINE).astype(int)
    # Keep even a note that we softened in this exclusion list.
    ix = np.searchsorted(known, pos)
    left, right = known[np.maximum(ix - 1, 0)], known[np.minimum(ix, len(known) - 1)]
    nearest = np.where(abs(pos - left) < abs(pos - right), left, right)
    gap = abs(pos - nearest) / f.fps
    refs = np.flatnonzero((gap <= 0.04) & (weights[nearest] >= 0.60) & (rise >= 11) & (fall >= 9) & (db[peaks] >= floor + 4))
    refs = refs[np.unique(nearest[refs], return_index=True)[1]]
    missing = np.flatnonzero((gap >= 0.06) & (f.s["bass"][pos] >= 0.45))
    if len(refs) < 2 or not len(missing):
        return

    # Normalised waveform correlation over 120 ms, allowing 13 ms of peak jitter.
    # Bound the work on long tracks by sampling references across the song.
    if len(refs) > 24:
        refs = refs[np.linspace(0, len(refs) - 1, 24).astype(int)]
    windows = np.lib.stride_tricks.sliding_window_view(wave, 144)
    start = peaks * 5 - 48

    def unit(v):
        return v / np.maximum(np.linalg.norm(v, axis=-1, keepdims=True), 1e-9)

    templates = unit(windows[start[refs]])
    ref_level = np.median(db[peaks[refs]])
    for first in range(0, len(missing), 128):
        ids = missing[first:first + 128]
        shapes = unit(windows[start[ids, None] + np.arange(-16, 17)])
        score = (shapes @ templates.T).max(axis=1)
        # Use the second best match, so a single similar sound cannot promote a note.
        match = np.partition(score, -2, axis=1)[:, -2]
        ok = match >= 0.78
        rel = np.clip((db[peaks[ids]] - ref_level + 10) / 10, 0, 1)
        weights[pos[ids[ok]]] = ((0.43 + 0.41 * rel) * match)[ok]


def kick_weights(f: Features, hits: np.ndarray) -> np.ndarray:
    """One weight per attack frame. Keep the original hit table intact for the camera and lights."""
    weights = np.zeros(f.n, np.float32)
    kicks = hits[hits[:, 5] > 0]
    frames = kicks[:, 0].astype(int)
    weights[frames] = kicks[:, 5]
    if not len(frames) or f.n < f.fps or getattr(f, "_lp", None) is None:
        return weights
    wave, db, low = _punch(f)

    # A sustained note coming out of a gap can score a maximum low-end jump.
    # Look for a short decay in either band before giving it a sharp pulse.
    # Skip rolls (the next drum is already in the decay window) and main drops
    # (a kick within 50 ms of a drop's ring, which is born on the impact's frame).
    ring = hits[hits[:, 2] > 0, 0]
    at_drop = np.zeros(len(frames), bool) if not len(ring) else np.abs(kicks[:, :1] - ring[None, :]).min(1) <= 0.05 * f.fps
    spaced = (np.diff(frames, append=f.n) >= 0.18 * f.fps) & ~at_drop
    at = np.rint(frames[spaced, None] * FINE / f.fps).astype(int)
    if len(at):
        early = (at + np.arange(-2, 14)).clip(0, len(db) - 1)
        late = (at + np.arange(25, 44)).clip(0, len(db) - 1)
        peak, body = low[early].max(1), db[early].max(1)
        fall = peak - np.median(low[late], axis=1)
        # Only soften steady notes. Keep the transient of an 808 over a sustained
        # fundamental if its upper body is audible and dies away quickly.
        held = np.clip((2.2 - fall) / 1.2, 0, 1) * np.clip((1.2 - low[late].std(1)) / 0.5, 0, 1)
        bite = np.clip((body - peak + 20) / 6, 0, 1) * np.clip((body - np.median(db[late], axis=1) - 4) / 3, 0, 1)
        weights[frames[spaced]] *= 1 - held * (1 - bite)
    _recover(f, weights, frames, wave, db)
    return weights


def motion(f: Features, hits: np.ndarray) -> tuple[np.ndarray, np.ndarray]:
    """Loud-section radius change before scene/song gain, and attack weights for the wind-up."""
    # The bass level already has a 200 ms release. Round its fast attack too so a
    # note carries the badge smoothly and a falling bass can't cancel a kick.
    bass = _env(f.s["bass"], f.fps, 0.080, 0.090)
    weights = kick_weights(f, hits)

    # A kick peaks within one frame and returns to the moving bass level in
    # 180 ms or before the next hit, whichever comes first. Never max a new
    # kick against the previous one's tail: that can swallow a lighter kick.
    frames = np.flatnonzero(weights)
    pulse = np.zeros(f.n, np.float32)
    for i, stop in zip(frames, np.append(frames[1:], f.n)):
        end = min(round(0.18 * f.fps), max(1, stop - i - 1))
        peak = 1 if f.fps >= 50 and end >= 3 else 0
        if peak:
            pulse[i] = 0.60 * weights[i]
        t = np.arange(end - peak) / (end - peak)
        pulse[i + peak:i + end] = weights[i] * (1 - t * t * (3 - 2 * t))
    return 0.025 * bass + 0.055 * pulse, weights
