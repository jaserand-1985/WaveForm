"""Motion of the badge in loud passages. Bass sets its resting size, kicks move it from there.

Built once per song from the same analysis as the picture. Extra matches belong only to the
badge. They never move a drop, add a ring, flash the lights or push the camera.

Every decision (a held note softened, a kick next to a drop's ring, a quieter copy of a kick found)
is made from each kick's own tick at FINE and the analysis' own length and 60 Hz bass, and only then
put on the video's frames: the badge does the same at every frame rate (docs/AUDIO_TIMING_REVIEW.md 4).
"""
from __future__ import annotations

import numpy as np

from .analyze import EXACT, FINE, RATE, SR, Features, _band, _env, _locmax, frames_at


def _punch(f: Features) -> tuple[np.ndarray, np.ndarray, np.ndarray]:
    """The 90-250 Hz body of a kick at 1200 Hz and 10 ms power curves at 240 Hz.

    The oscilloscope already has low-passed mono, including 4096 samples of padding
    at each end. A box average before decimation further suppresses high frequencies.
    """
    rate = FINE * 5
    step = SR // rate
    heard = getattr(f, "_heard", None)                    # the analysis' own length, the same at every fps
    samples = f._lp[4096:4096 + (heard.n_out * (SR // RATE) if heard is not None else f.n * (SR // f.fps))]
    mono = samples[:len(samples) // step * step].reshape(-1, step).mean(axis=1, dtype=np.float32)
    n = 1 << (len(mono) - 1).bit_length()
    band = _band(np.fft.rfftfreq(n, 1 / rate), 90, 30, 250, 100)
    wave = np.fft.irfft(np.fft.rfft(mono, n) * band, n)[:len(mono)]

    def level(x):
        power = np.convolve(x * x, np.ones(12) / 12, "same")[::5]
        return 10 * np.log10(power + 1e-14)

    return wave, level(wave), level(mono)


def _recover(f: Features, weights: np.ndarray, known: np.ndarray, wave: np.ndarray, db: np.ndarray) -> list:
    """Find quieter repetitions of the song's own kicks, even between beats: [(tick at FINE, weight)].

    A held bass can hide the low-end jump, and there may be no click at all.
    Compare the shape of each short, prominent punch with two or more separate
    known kicks. A beat position or a peak in the bass alone is insufficient.
    known: the kicks' own ticks at FINE, in time order; weights: theirs.
    """
    if np.count_nonzero(weights >= 0.60) < 2:
        return []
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
    pos = peaks - 4                                        # the attack's own tick at FINE
    # Keep even a note that we softened in this exclusion list.
    ix = np.searchsorted(known, pos)
    li, ri = np.maximum(ix - 1, 0), np.minimum(ix, len(known) - 1)
    near = np.where(abs(pos - known[li]) < abs(pos - known[ri]), li, ri)
    gap = abs(pos - known[near]) / FINE
    refs = np.flatnonzero((gap <= 0.04) & (weights[near] >= 0.60) & (rise >= 11) & (fall >= 9) & (db[peaks] >= floor + 4))
    refs = refs[np.unique(near[refs], return_index=True)[1]]
    heard = getattr(f, "_heard", None)                     # the bass there: the analysis' own, at 60 Hz
    bass = heard.s["bass"][np.minimum(frames_at(pos, FINE, RATE), len(heard.s["bass"]) - 1)] if heard is not None else \
        f.s["bass"][np.minimum(frames_at(pos, FINE, f.fps), len(f.s["bass"]) - 1)]
    missing = np.flatnonzero((gap >= 0.06) & (bass >= 0.45))
    if len(refs) < 2 or not len(missing):
        return []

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
    out = []
    for first in range(0, len(missing), 128):
        ids = missing[first:first + 128]
        shapes = unit(windows[start[ids, None] + np.arange(-16, 17)])
        score = (shapes @ templates.T).max(axis=1)
        # Use the second best match, so a single similar sound cannot promote a note.
        match = np.partition(score, -2, axis=1)[:, -2]
        ok = match >= 0.78
        rel = np.clip((db[peaks[ids]] - ref_level + 10) / 10, 0, 1)
        out += [(int(p), float(w)) for p, w in zip(pos[ids[ok]], ((0.43 + 0.41 * rel) * match)[ok])]
    return out


def _ticks(f: Features, frames: np.ndarray) -> np.ndarray:
    """The own tick at FINE of the hit on each of these frames (Features.hit_ticks; a frame with no hit of its own, or an
    analysis without them: the frame's moment)."""
    src, hits = getattr(f, "hit_ticks", None), getattr(f, "hits", None)
    own = dict(zip(hits[:, 0].astype(int).tolist(), src.tolist())) if src is not None and hits is not None and len(src) == len(hits) else {}
    return np.array([own.get(int(a), int(round(a * FINE / f.fps))) for a in frames], np.int64)


def kick_weights(f: Features, hits: np.ndarray) -> np.ndarray:
    """One weight per attack frame. Keep the original hit table intact for the camera and lights. Decided from each
    kick's own tick and the analysis' own (see the module), then put on the video's frames."""
    weights = np.zeros(f.n, np.float32)
    kicks = hits[hits[:, 5] > 0]
    frames = kicks[:, 0].astype(int)
    weights[frames] = kicks[:, 5]
    if not len(frames) or f.n < f.fps or getattr(f, "_lp", None) is None:
        return weights
    wave, db, low = _punch(f)
    ticks, w = _ticks(f, frames), kicks[:, 5].astype(np.float64)
    t = ticks / FINE
    heard, part = getattr(f, "_heard", None), getattr(f, "_part", None)
    end = heard.n_out / RATE if heard is not None else f.n / f.fps

    # A sustained note coming out of a gap can score a maximum low-end jump.
    # Look for a short decay in either band before giving it a sharp pulse.
    # Skip rolls (the next drum is already in the decay window) and main drops
    # (a kick within 50 ms of a drop's ring, which is born on the impact's moment).
    if isinstance(part, dict) and "exact" in part:
        ring = np.array([qa / EXACT for (qa, _), (_, _, main) in zip(part["exact"], part["events"]) if main])
    else:
        ring = hits[hits[:, 2] > 0, 0] / f.fps
    at_drop = np.zeros(len(t), bool) if not len(ring) else np.abs(t[:, None] - ring[None, :]).min(1) <= 0.05 + 1e-9
    spaced = (np.diff(t, append=end) >= 0.18) & ~at_drop
    at = ticks[spaced, None]
    if len(at):
        early = (at + np.arange(-2, 14)).clip(0, len(db) - 1)
        late = (at + np.arange(25, 44)).clip(0, len(db) - 1)
        peak, body = low[early].max(1), db[early].max(1)
        fall = peak - np.median(low[late], axis=1)
        # Only soften steady notes. Keep the transient of an 808 over a sustained
        # fundamental if its upper body is audible and dies away quickly.
        held = np.clip((2.2 - fall) / 1.2, 0, 1) * np.clip((1.2 - low[late].std(1)) / 0.5, 0, 1)
        bite = np.clip((body - peak + 20) / 6, 0, 1) * np.clip((body - np.median(db[late], axis=1) - 4) / 3, 0, 1)
        w[spaced] *= 1 - held * (1 - bite)
    weights[frames] = w
    order = np.argsort(ticks, kind="stable")
    for tick, x in _recover(f, w[order], ticks[order], wave, db):
        a = int(frames_at(tick, FINE, f.fps))
        if 0 <= a < f.n:
            weights[a] = x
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
