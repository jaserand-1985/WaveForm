"""Audio analysis: song file -> per-frame features that drive the shaders.

numpy only; ffmpeg decodes. The song is analysed once, at RATE (60) frames a second, whatever the video's frame
rate: every quality preset, the editor's timeline and every still read the same events (drops, sections, drum hits).
A video's frames are projected from it (project): row i describes the audio at t = i / fps, a continuous value read
at that moment, a discrete event (a drum hit, a drop, the end of a section) put on its nearest frame once (frame_of),
and the envelopes built on those frames, so a 30 fps draft never loses an impact on an odd frame.

Because rendering is offline the analysis is allowed to look ahead. That is what makes the
visuals feel "tight": impulses peak on the exact frame of the hit, and `build` ramps up
*before* a drop that a live visualizer could not know was coming.

    python -m stviz.analyze "song.mp4" [debug.png]     # print summary, write debug picture
    python -m stviz.analyze --selftest                 # synthetic-audio check, no files needed
"""
from __future__ import annotations

import hashlib
import math
import os
import subprocess
import sys
from array import array
from concurrent.futures import ThreadPoolExecutor
from dataclasses import dataclass, field

import numpy as np

SR = 48000        # analysis sample rate (ffmpeg resamples to this)
RATE = 60         # the analysis' own frames ("ticks") a second, whatever the video's: one timeline for every output
HOP = SR // RATE
N_BANDS = 128     # log-spaced spectrum bands, 30 Hz .. 16 kHz
HIST = 256        # spectrum history rows handed to shaders, one row per 1/60 s (4.27 s total)
WAVE_N = 1024     # waveform points per frame (2048 samples decimated x2, ~43 ms)
FINE = 240        # the drum hits are read at this many frames a second, whatever the video's rate (_hits)
FINE_HOP = SR // FINE

SCALARS = ("bass", "mid", "high", "level", "energy", "kick", "hit",
           "kick_acc", "hit_acc", "flow", "drop", "build", "impact", "loud")
CONTINUOUS = ("bass", "mid", "high", "level", "energy", "flow", "loud")   # read at each frame's moment (project)
# the rest are envelopes of events, built on each video's own frames: kick, hit, kick_acc, hit_acc and DROP_SCALARS


def frame_of(t: float, fps: int) -> int:
    """The frame a moment t (seconds) is shown on at fps: the nearest one, and a moment halfway between two frames on
    the later one. The one rule for every event (a drum hit, a drop, its ring, the end of a section) at every rate, and
    from the moment itself: never through another rate's frames, never cut off (int(t * fps)). The 1e-6 of a frame
    keeps a halfway moment written in milliseconds (50.025 s at 60 fps) from falling short by a float's last digit."""
    return int(math.floor(t * fps + 0.5 + 1e-6))


def frames_of(t: np.ndarray, fps: int) -> np.ndarray:
    """frame_of for many moments."""
    return np.floor(np.asarray(t, np.float64) * fps + 0.5 + 1e-6).astype(np.int64)


EXACT = math.lcm(RATE, 1000)   # a drop's start and end are kept as whole 1/EXACT s (drop_part "exact"): a tick and a millisecond both are


def frame_at(q: int, rate: int, fps: int) -> int:
    """The frame (at fps) of a moment that is a whole number q of 1/rate s: a drum hit's tick at FINE, a drop's or an
    onset's at RATE, a time placed by hand in milliseconds (rate 1000). frame_of's rule (the nearest frame, a moment
    halfway between two on the later one) in integers, so exactly: an event is put on a video's frame once, from its
    own count, never through seconds or another rate's frames (docs/AUDIO_TIMING_REVIEW.md 2: a tie divided in
    float32, or rounded to the millisecond first, went to the earlier frame)."""
    return (2 * int(q) * fps + rate) // (2 * rate)


def frames_at(q, rate: int, fps: int) -> np.ndarray:
    """frame_at for many counts (a float array of whole counts, as Heard keeps its hits, is read as the counts it holds)."""
    q = np.rint(np.asarray(q, np.float64)).astype(np.int64)
    return (2 * q * fps + rate) // (2 * rate)


def ms_of(t) -> int:
    """A time placed by hand (seconds, as the settings hold it: at most three decimals) in whole milliseconds."""
    return int(round(float(t) * 1000))


@dataclass
class Features:
    fps: int
    n: int                    # frames to render (trailing silence already trimmed)
    duration: float           # n / fps
    spec: np.ndarray          # [ticks, N_BANDS] float32 0..1 at RATE, smoothed, per-song normalised (spec_slab reads it)
    s: dict                   # name -> [frames] float32, see SCALARS
    drops: list               # [(start_s, end_s)] the drops: main ones and soft ones (see _drops_from), as their source has them
    rings: list               # [start_s] of the main drops: the ones that get the ring
    hits: np.ndarray          # [m, 6] float32, one row per drum hit: frame, strength, punch, kick, attack, decay (see _hits)
    _pcm: np.ndarray          # padded stereo PCM, for wave()
    _lp: np.ndarray           # padded low-passed mono, oscilloscope trigger
    _peak: float
    events: list = field(default_factory=list)   # [(start frame, end frame, main)]: the drops on this video's frames
    beats: object = None      # the picture's beat (Beats, from the drum hits at RATE): the same at every frame rate
    hit_ticks: np.ndarray = None   # [m] int64: each drum hit's own moment (hits' rows), in ticks of FINE: what is decided
                                   # about a hit (on the beat, how heavy, a run) is decided from it, the same at every fps
    _heard: object = None     # what it was projected from (Heard, drop part): at() projects it again
    _part: object = None

    def scalars(self, i: int) -> dict:
        return {k: float(v[i]) for k, v in self.s.items()}

    def spec_slab(self, i: int) -> np.ndarray:
        """[HIST, N_BANDS] uint8. Row 0 = now, row k = k/60 s ago, read from the analysis' own rows whatever the fps."""
        idx = frame_at(i, self.fps, RATE) - np.arange(HIST)
        slab = self.spec[np.clip(idx, 0, len(self.spec) - 1)]
        slab[idx < 0] = 0.0
        return (slab * 255.0 + 0.5).astype(np.uint8)

    def at(self, fps: int) -> "Features":
        """The same analysis on another frame rate's frames (mood is measured on RATE's, as it was tuned)."""
        if fps == self.fps or self._heard is None:
            return self
        return project(self._heard, self._part, fps)

    def wave(self, i: int) -> np.ndarray:
        """[WAVE_N, 2] float32 -1..1 (L, R), aligned on a rising zero crossing so it holds still."""
        pad = 4096
        c = i * (SR // self.fps) + pad
        seg = self._lp[c - 600:c + 600]
        z = np.flatnonzero((seg[:-1] < 0) & (seg[1:] >= 0))
        if len(z):
            c += int(z[np.argmin(np.abs(z - 600))]) - 600
        w = self._pcm[c - WAVE_N:c + WAVE_N]
        return np.clip(0.5 * (w[0::2] + w[1::2]) / self._peak, -1, 1).astype(np.float32)


@dataclass
class Heard:
    """Everything analyze_pcm works out of a song that its drops do not change (listen()), at RATE, for every frame rate;
    drop_part() finds the drops on it and project() puts both on a video's frames, each in a fraction of a second.
    stviz.preview keeps this on disk, one per song file, so another drop list (placed in the app's Drops sheet, or the
    finder's own for its timeline) or another quality does not analyse the whole song again."""
    n: int                    # ticks (1 / RATE s) in the file
    n_out: int                # ticks to render (trailing silence trimmed)
    spec: np.ndarray          # Features.spec, [n_out, N_BANDS] at RATE
    s: dict                   # the CONTINUOUS scalars at RATE
    hits: np.ndarray          # the picture's drum hits (_hits): Features.hits with the time in FINE frames
    onsets: np.ndarray        # [k, 2] the high band's onsets (tick, strength 0.3..1): u_hit and hit_acc
    secs: list                # the loud sections the energy curve found (_find_drops), ticks
    drums: np.ndarray         # the drum hits as the drop finder reads them (_drums), ticks
    curves: tuple             # (pl, bs, sub, air): _drops_from's four curves, dB per tick
    _pcm: np.ndarray
    _lp: np.ndarray
    _peak: float


DROP_SCALARS = ("drop", "build", "impact")      # the scalars the drops make (project, from drop_part's events)


# ------------------------------------------------------------------------------------ helpers

def decode(path: str) -> np.ndarray:
    """Any media file -> [samples, 2] float32 at SR. ffmpeg honours the MP4 edit list, so
    sample 0 is presentation time 0 (no AAC priming offset)."""
    cmd = ["ffmpeg", "-v", "error", "-i", path, "-vn", "-ac", "2", "-ar", str(SR), "-f", "f32le", "-"]
    raw = subprocess.run(cmd, capture_output=True, check=True).stdout
    return np.frombuffer(raw, np.float32).reshape(-1, 2)


def _stft(x, n_fft, hop, n):
    """|STFT|, frame i centred on sample i*hop. In chunks of 1024 frames, so memory stays bounded, worked out on a few
    threads at once (each chunk is its own numbers; numpy's FFT lets go of the interpreter while it works). A chunk's
    frames are a strided view of the signal, not copied out through an index array."""
    xp = np.pad(x, (n_fft // 2, n_fft + hop))
    win = np.hanning(n_fft).astype(np.float32)
    out = np.empty((n, n_fft // 2 + 1), np.float32)
    frames = np.lib.stride_tricks.sliding_window_view(xp, n_fft)     # row k: xp[k : k + n_fft]

    def part(a):
        b = min(a + 1024, n)
        out[a:b] = np.abs(np.fft.rfft(frames[a * hop:(b - 1) * hop + 1:hop] * win, axis=1))
    with ThreadPoolExecutor(max_workers=_workers(4)) as pool:
        list(pool.map(part, range(0, n, 1024)))
    return out


def _workers(most: int) -> int:
    """Threads for one part of the analysis: at most `most`, and at most half the processors (a render may be running)."""
    return max(1, min(most, (os.cpu_count() or 1) // 2))


def _band_matrix(n_fft, fmin=30.0, fmax=16000.0):
    """Triangular log-spaced filterbank. Low bands are narrower than one FFT bin, so each
    triangle is widened to at least +-1 bin (they interpolate instead of going empty)."""
    freqs = np.fft.rfftfreq(n_fft, 1 / SR)
    edges = np.geomspace(fmin, fmax, N_BANDS + 2)
    df = freqs[1]
    W = np.zeros((N_BANDS, len(freqs)), np.float32)
    for k in range(N_BANDS):
        c = edges[k + 1]
        lo, hi = min(edges[k], c - df), max(edges[k + 2], c + df)
        W[k] = np.clip(np.minimum((freqs - lo) / (c - lo), (hi - freqs) / (hi - c)), 0, None)
        W[k] /= W[k].sum()
    return W, edges[1:-1]


def _env(x, fps, attack, release):
    """Attack/release follower (seconds). attack=0 -> instant rise. A single curve (1-D, float32 or float64) is followed
    by _env_line: the same numbers, fifteen times as fast."""
    a = 1.0 if attack <= 0 else 1 - np.exp(-1 / (fps * attack))
    r = 1 - np.exp(-1 / (fps * release))
    if x.ndim == 1 and x.dtype in (np.float32, np.float64) and len(x):
        return _env_line(x, float(a), float(r))
    y = np.empty_like(x)
    y[0] = x[0]
    for i in range(1, len(x)):
        d = x[i] - y[i - 1]
        y[i] = y[i - 1] + d * np.where(d > 0, a, r)
    return y


def _env_line(x, a: float, r: float) -> np.ndarray:
    """_env's steps for one curve in Python floats, each result rounded to the curve's own precision as numpy stores it
    (an array("f") slot rounds as a float32 array does): x[i] - y[i-1] at that precision, the rest in double, as numpy
    works out a float32 value times a float64 one. A Python loop of numpy steps took 50 ms a curve, and held up the
    analysis's other threads."""
    code = "f" if x.dtype == np.float32 else "d"
    xs = x.tolist()
    out = array(code, bytes(x.itemsize * len(xs)))
    step = array(code, [0.0])
    out[0] = xs[0]
    prev = out[0]
    for i in range(1, len(xs)):
        step[0] = xs[i] - prev
        d = step[0]
        out[i] = prev + d * (a if d > 0 else r)
        prev = out[i]
    return np.frombuffer(out, np.dtype(code)).copy()


def _gauss(x, sigma):
    """Zero-phase gaussian smoothing, sigma in frames, edges reflected."""
    r = max(1, int(sigma * 3))
    k = np.exp(-0.5 * (np.arange(-r, r + 1) / sigma) ** 2)
    return np.convolve(np.pad(x, r, mode="reflect"), k / k.sum(), mode="valid").astype(np.float32)


def _onsets(mag, freqs, lo, hi, fps, scale):
    """Spectral-flux onsets in [lo, hi) Hz -> (frame indices, strengths 0.3..1)."""
    L = np.log1p(mag[:, (freqs >= lo) & (freqs < hi)] * (100.0 / scale))
    o = np.concatenate([[0.0], np.maximum(L[1:] - L[:-1], 0).sum(1)])
    n, w, g = len(o), int(0.5 * fps), max(1, int(0.10 * fps))
    c = np.concatenate([[0.0], np.cumsum(o)])
    i = np.arange(n)
    a, b = np.clip(i - w, 0, n), np.clip(i + w + 1, 0, n)
    thr = 1.4 * (c[b] - c[a]) / (b - a) + 0.08 * np.percentile(o, 99)   # adaptive + floor
    peaks = []
    for j in np.flatnonzero(o > thr):
        if o[j] >= o[max(0, j - g):j + g + 1].max() and (not peaks or j - peaks[-1] >= g):
            peaks.append(j)
    peaks = np.array(peaks, int)
    # ^1.5: these songs have a low-band onset on most 8th notes (kick + bass notes). Strong hits
    # stay near 1, weak ones fall away so the picture pulses on the kick instead of flickering.
    amp = np.clip(o[peaks] / (np.percentile(o[peaks], 90) + 1e-9), 0, 1) ** 1.5 if len(peaks) else peaks
    return peaks, amp.astype(np.float32), (o / (np.percentile(o, 99) + 1e-9)).astype(np.float32)


def _peaks(o, fps):
    """Frames where the onset curve o peaks over its own surroundings, at least 0.1 s apart."""
    n, w, g = len(o), int(0.5 * fps), max(1, int(0.10 * fps))
    c = np.concatenate([[0.0], np.cumsum(o)])
    i = np.arange(n)
    a, b = np.clip(i - w, 0, n), np.clip(i + w + 1, 0, n)
    thr = 1.4 * (c[b] - c[a]) / (b - a) + 0.08 * np.percentile(o, 99)
    peaks = []
    for j in np.flatnonzero(o > thr):
        if o[j] >= o[max(0, j - g):j + g + 1].max() and (not peaks or j - peaks[-1] >= g):
            peaks.append(j)
    return np.array(peaks, int)


def _drums(mag, freqs, fps, scale):
    """Drum hits as the DROP FINDER reads them -> [m, 4] float32 rows of (frame, strength, punch, kick), in
    time order: what the beat grid is laid on and what a drop's start is pinned to (_drops_from, whose
    rules were tuned on these numbers). The picture's kicks come from _hits, a later and steadier reading
    of the same drums; this one stays as it is so that no confirmed drop moves.

    A hit is a peak of the low band's onset curve (the kick drum, 30-150 Hz) or of the broadband
    one (snare, clap: the mid and the high band rising together). The low band alone under-rates
    half the hard hits of a drop: a snare has little down there, and a kick over a held bass note
    rises less than the same kick in a gap. (Nova Horizon's drop has a clap every 0.83 s, all as
    loud as each other to the ear; in the low band they measure 0.9, 0.9, 0.7, 0.7, 0.6, 0.6.)

    strength: the hit against the song's own hard hits, 0..1.5 (the 90th percentile of its
              detector's peaks is 1); the larger of the two when both detectors fire.
    punch   : 0..1 in absolute terms, how sharp the transient is: the low band's jump in dB across
              the hit, or the broadband flux. A soft bass swell has no punch however regular it is.
    kick    : the low band's share of it, on the same scale as strength; 0 for a hit that is all
              snare or clap. A drop starts on a kick (_drop_starts).
    Two hits less than 0.12 s apart are one hit, the stronger."""
    def flux(lo, hi):
        L = np.log1p(mag[:, (freqs >= lo) & (freqs < hi)] * (100.0 / scale))
        return np.concatenate([[0.0], np.maximum(L[1:] - L[:-1], 0).mean(1)])

    low, snare = flux(30, 150), np.sqrt(flux(200, 2000) * flux(2000, 10000))
    db = 10 * np.log10((mag[:, (freqs >= 30) & (freqs < 150)] ** 2).mean(1) + 1e-12)
    n, ev = len(low), []
    for o, kind in ((low, 0), (snare, 1)):
        pk = _peaks(o, fps)
        if not len(pk):
            continue
        # The floors are a little under the weakest of the 38 songs of December 2026 (0.88 and 0.50):
        # a song with no drum of a kind at all does not have its hi-hats promoted to hard hits.
        ref = max(np.percentile(o[pk], 90), 0.70 if kind == 0 else 0.45)
        for j in pk:
            if kind == 0:                                        # dB the low band rises: loudest of the 4 frames from the hit on, over the quietest of the 3 before
                punch = (db[j:j + 4].max() - db[max(j - 4, 0):max(j - 1, 1)].min() - 4.0) / 8.0
            else:
                punch = (o[j] - 0.30) / 0.35
            s = float(min(o[j] / ref, 1.5))
            ev.append((int(j), s, float(np.clip(punch, 0.0, 1.0)), s if kind == 0 else 0.0))
    ev.sort()
    out, gap = [], int(round(0.12 * fps))
    for j, s, pu, lo in ev:
        if out and j - out[-1][0] < gap:
            k, s0, p0, l0 = out[-1]
            near = j - k <= max(1, int(round(0.05 * fps)))       # the two detectors on the same hit: it began at the earlier frame
            out[-1] = (k if near or s0 >= s else j, max(s0, s), max(p0, pu), max(l0, lo))
        else:
            out.append((j, s, pu, lo))
    return np.array(out, np.float32).reshape(-1, 4)


def _fine_curves(mono):
    """(perc, lowrise, punch): two onset curves and one level at FINE frames a second, whatever the video's frame rate.

    perc    : dB that at least half of the bands between 150 Hz and 16 kHz rise within 12 ms. A drum is a
              vertical line in a spectrogram, a note is a horizontal one: the median over the bands is blind to
              notes and to hi-hats (too few bands) and sees a kick's click, a snare or a clap however loud the
              bass and the chords under it are.
    lowrise : dB the 30-150 Hz band rises over what was there: over the quietest of the 30 ms before, and
              over the usual level of the 40-120 ms before (a held bass that dips for an instant and comes
              back has not been hit again).
    punch   : the 90-250 Hz band's level in dB over 10 ms: where a kick's punch is, a held bass's upper part, and little
              of a snare. A kick under a loud bass hardly lifts the 30-150 Hz band, but its punch here rises 15-30 dB in a
              few milliseconds and dies within 0.2 s (_hits: attack and decay).
    perc is worked out on a thread of its own meanwhile: nothing of it is shared with the other two."""
    n = len(mono) // FINE_HOP
    with ThreadPoolExecutor(max_workers=1) as pool:
        perc = pool.submit(_perc_curve, mono, n)
        lowrise, punch = _low_curves(mono, n)
        return perc.result().astype(np.float32), lowrise.astype(np.float32), punch.astype(np.float32)


def _perc_curve(mono, n):
    """_fine_curves' perc (see there), n frames."""
    S = _stft(mono, 1024, FINE_HOP, n) ** 2
    fr = np.fft.rfftfreq(1024, 1 / SR)
    e = np.geomspace(150, 16000, 45)
    B = np.stack([S[:, (fr >= a) & (fr < b)].mean(1) for a, b in zip(e[:-1], e[1:]) if ((fr >= a) & (fr < b)).any()], 1)
    del S
    L = 10 * np.log10(B + np.percentile(B, 99, axis=0) * 10 ** -4.5 + 1e-20)
    D = np.zeros_like(L)
    D[3:] = np.maximum(L[3:] - np.minimum(L[1:-2], L[:-3]), 0)
    return np.median(D, axis=1)


def _band(ff, lo, lo_w, hi, hi_w):
    """A band-pass with soft edges on the frequencies ff (ascending): ease((ff - lo) / lo_w) * ease((hi - ff) / hi_w), ease
    a smoothstep clipped to 0..1. Worked out only between lo and hi: outside, one of the two is 0 and so is the product
    (the same +0.0 as working it out), a hundredth of the frequencies of a whole song's FFT."""
    def ease(t):
        u = np.clip(t, 0, 1)
        return u * u * (3 - 2 * u)
    out = np.zeros_like(ff)
    a, b = np.searchsorted(ff, lo, "right"), np.searchsorted(ff, hi, "left")
    out[a:b] = ease((ff[a:b] - lo) / lo_w) * ease((hi - ff[a:b]) / hi_w)
    return out


def _low_curves(mono, n):
    """_fine_curves' (lowrise, punch) (see there), n frames."""
    m = 1 << int(np.ceil(np.log2(max(len(mono), 2))))            # a power of two: the one long FFT stays fast
    X = np.fft.rfft(mono, m)                                     # both filters below are made from it (it was made twice)
    ff = np.fft.rfftfreq(m, 1 / SR)
    x = np.fft.irfft(X * _band(ff, 18, 30, 230, 110), m)[:len(mono)]   # wide soft edges: a sharp filter rings before the kick
    c = np.concatenate([[0.0], np.cumsum(x * x, dtype=np.float64)])
    del x                                                        # X stays instead: the memory used is as it was
    w, i = int(0.020 * SR), np.arange(n) * FINE_HOP
    lo, hi = np.clip(i - w // 2, 0, len(mono)), np.clip(i + w // 2, 0, len(mono))
    p = (c[hi] - c[lo]) / np.maximum(hi - lo, 1)
    ldb = 10 * np.log10(p + np.percentile(p, 99) * 1e-4 + 1e-20)
    f30, f40, f120 = (max(1, int(round(t * FINE))) for t in (0.030, 0.040, 0.120))
    pad = np.pad(ldb, (f120, 0), mode="edge")
    win = np.lib.stride_tricks.sliding_window_view(pad, f120 + 1)[:n]             # row t: ldb[t - f120 .. t]
    base = np.maximum(win[:, f120 - f30:f120].min(1), np.median(win[:, :f120 - f40 + 1], axis=1))
    y = np.fft.irfft(X * _band(ff, 90, 30, 250, 100), m)[:len(mono)]
    del X
    cy = np.concatenate([[0.0], np.cumsum(y * y, dtype=np.float64)])
    w10 = int(0.010 * SR)
    lo, hi = np.clip(i - w10 // 2, 0, len(mono)), np.clip(i + w10 // 2, 0, len(mono))
    q = (cy[hi] - cy[lo]) / np.maximum(hi - lo, 1)
    punch = 10 * np.log10(q + np.percentile(q, 99) * 1e-4 + 1e-20)
    return np.maximum(ldb - base, 0), punch


def _locmax(o, r):
    """Indices where o is positive and the largest within r either way."""
    big = np.lib.stride_tricks.sliding_window_view(np.pad(o, r, mode="constant"), 2 * r + 1).max(1)
    return np.flatnonzero((o > 0) & (o >= big))


def _hits(mono):
    """The drum hits the picture answers -> [m, 6] float32 rows of (time in FINE frames, strength, punch, kick, attack,
    decay), in time order (project puts each on a video's frame).
    One row per hit: the engine builds its kick impulse from these (gl.hit_table), so that every hit is answered
    once, on its frame, and equal hits are answered equally.

    A hit is a broadband transient (perc: a kick's click, a snare, a clap) or a jump of the low band (a kick with
    no click, an 808). Both are read in dB against what was sounding just before, with fixed marks, so a hit is
    worth the same wherever it falls:

        broadband  3 dB nothing .. 4.6 dB a hit at full size   (a busy mix's own flutter reaches 3.4 dB)
        low band   6 dB nothing .. 13 dB  a hit at full size   (a kick in a gap rises 15 dB and more)

    The rule before this one measured each band's mean rise against the song's own strongest peaks. Under a held
    bass or a wall of chords the same drum then measured a half or a quarter of itself (Velvet Eclipse's first
    drop: the six hits of its two-bar pattern came out 1.0 1.0 0.85 1.0 0.26 0.63), and a bass line's notes came
    out as full kicks (Unseen at 1:03). The owner: "detection for normal kicks seem to be off in places".

    strength: 0.4 at the lower mark, 0.9 at the upper one (gl.hit_table: 0.4 is no reaction, 0.9 all of it), to 1.5.
    punch   : 0..1, how sharp: 1 from the upper mark on. A hit under it is drawn softer as well as smaller.
    kick    : the low band's share on the same scale; 0 for a hit that is all snare or clap.
    attack  : dB the 90-250 Hz band (_fine_curves punch) rises over the quietest of the 25 ms before; decay: dB it falls
              from that peak to its level 0.12-0.22 s later. A kick under a held bass lifts the low band too little to be
              a kick above (The Infinite Inside's drop: 0-5 dB where it needs 6), but its punch rises 20-26 dB and dies
              18-40 (a snare 2-12 and little; a vocal or synth coming in rises and stays). gl.hit_table counts such a hit
              on the beat as a kick (the owner: "its like we are missing some kicks").
    Time: the click's when there is one within 40 ms of the low band's jump, else where that jump was half done.
    Two hits less than 0.06 s apart are one, the stronger, at its own time: up to about 16 a second, so the fastest
    double bass drum runs (12 and 13 a second) are seen kick by kick. It was 0.12 s, which merged them in pairs; the
    owner: "seeing all the kicks is important even rapid ones", "limit should be high"."""
    perc, lowrise, pdb = _fine_curves(mono)
    ev = {}                                                      # fine frame -> [strength, punch, kick]
    for k in _locmax(perc, int(0.05 * FINE)):
        x = (perc[k] - 3.0) / 1.6
        if x > 0:
            ev[int(k)] = [float(min(0.4 + 0.5 * x, 1.5)), float(min(x, 1.0)), 0.0]
    bb = np.array(sorted(ev), int)
    for k in _locmax(lowrise, int(0.05 * FINE)):
        x = (lowrise[k] - 6.0) / 7.0
        if x <= 0:
            continue
        s, on = float(min(0.4 + 0.5 * x, 1.5)), int(k)
        while on > k - 8 and on > 0 and lowrise[on - 1] >= 0.5 * lowrise[k]:
            on -= 1
        on += 1                                                  # the level is read over 20 ms centred on the frame: it starts to rise early
        j = int(np.searchsorted(bb, on))
        near = [int(b) for b in bb[max(j - 1, 0):j + 1] if abs(int(b) - on) <= int(0.04 * FINE)]
        if near:
            b = min(near, key=lambda b: abs(b - on))
            ev[b] = [max(ev[b][0], s), max(ev[b][1], float(min(x, 1.0))), s]
        else:
            ev[on] = [s, float(min(x, 1.0)), s]
    out, gap = [], int(round(0.06 * FINE))
    for k in sorted(ev):
        s, pu, lo = ev[k]
        if out and k - out[-1][0] < gap:
            if s > out[-1][1]:
                out[-1] = (k, s, max(pu, out[-1][2]), max(lo, out[-1][3]))
        else:
            out.append((k, s, pu, lo))
    r40, b25, d0, d1 = (max(1, int(round(t * FINE))) for t in (0.040, 0.025, 0.120, 0.220))
    rows = []
    for k, s, pu, lo in out:
        top = float(pdb[k:k + r40].max()) if k < len(pdb) else 0.0
        before = float(pdb[max(k - b25, 0):max(k, 1)].min())
        after = pdb[k + d0:k + d1]
        rows.append((k, s, pu, lo, max(top - before, 0.0), max(top - float(np.median(after)), 0.0) if len(after) else 0.0))
    return np.array(rows, np.float32).reshape(-1, 6)


def _aweight(f):
    """A-weighting as a power factor: how loud a frequency sounds, roughly. A sub-bass rumble that is a lot of power
    counts for little; the mid-range counts most."""
    f2 = np.maximum(f, 1.0) ** 2
    ra = (12194.0 ** 2 * f2 * f2) / ((f2 + 20.6 ** 2) * np.sqrt((f2 + 107.7 ** 2) * (f2 + 737.9 ** 2)) * (f2 + 12194.0 ** 2))
    return ra ** 2


def _loudness(pw, freqs, fps):
    """How loud the song sounds now against its own average, as an amplitude ratio: 1 at the song's average loudness,
    0.5 six decibels under it, 1.4 three over. A-weighted, a power mean over 0.3 s, then up fast (0.05 s) and down
    slowly (0.4 s). The average is over the frames that are not near-silence. For visuals that should be as big as the
    music is loud ("normalized around the actual volume or average volume")."""
    pl = (pw * _aweight(freqs)).sum(1) + 1e-12
    k = max(1, int(0.3 * fps))
    db = 10 * np.log10(np.convolve(pl, np.ones(k) / k, mode="same") + 1e-12)
    audible = db > np.percentile(db, 98) - 40.0
    avg = 10 * np.log10(np.mean(10 ** (db[audible] / 10)) + 1e-12)
    return _env(np.clip(10 ** ((db - avg) / 20.0), 0.0, 2.0).astype(np.float32), fps, 0.05, 0.4)


_GRIDS: dict = {}       # _beat_grid's answers by the hits they came from: gl.hit_table asks again for every look of a song


def _beat_grid(hits, fps, period=None):
    """_beat_grid_of, each answer kept (the last 16): the same hits give the same grid, and the scan takes a tenth of a
    second or more."""
    hits = np.asarray(hits)
    key = (hashlib.sha1(np.ascontiguousarray(hits).tobytes()).hexdigest(), hits.shape, hits.dtype.str, fps, period)
    if key not in _GRIDS:
        if len(_GRIDS) >= 16:
            _GRIDS.pop(next(iter(_GRIDS)))
        _GRIDS[key] = _beat_grid_of(hits, fps, period)
    return _GRIDS[key]


def _beat_grid_of(hits, fps, period=None):
    """The song's beat from its drum hits: (period, phase, step) in seconds, or None when the hits keep no steady
    tempo. A hit is on the beat when (time - phase) is a whole number of steps.

    The 38 songs of December 2026 are all at one fixed, whole tempo each (102 to 150 BPM), and every drop the owner
    confirmed by ear sits on a beat of it, to a frame: drops of one song are whole beats apart, mostly whole bars.
    That makes the grid the surest way to tell the drop's kick from the pick-up notes of the fill before it, which are
    an eighth or a sixteenth off it (Cosmic 0:26.6 against 0:26.8, Velvet Eclipse 1:19.9 against 1:19.7).

    period: found by how well the hits line up on its eighth notes, scanned from 80 to 200 BPM; a tempo within 0.04 BPM
            of a whole or half one is that one. `period` given: only the phase is measured.
    phase : of the two eighths, the beat is the one that holds the hard hits (strength cubed: right on 37 of the 38;
            the 38th has them on both alike, and for a song like that step is the eighth: either may be the beat)."""
    h = hits[hits[:, 1] >= 0.6]
    if len(h) < 40:
        return None
    t, w = h[:, 0] / fps, np.minimum(h[:, 1], 1.5)

    def coh(ps):
        out = np.empty(len(ps))

        def part(i):                                             # 500 periods: each its own numbers, in its own rows
            out[i:i + 500] = np.abs((w[None, :] * np.exp(4j * np.pi * t[None, :] / ps[i:i + 500, None])).sum(1))
        starts = range(0, len(ps), 500)
        if len(starts) > 1:                                      # the scan's 18 parts on several threads at once
            with ThreadPoolExecutor(max_workers=_workers(8)) as pool:
                list(pool.map(part, starts))
        else:
            part(0)
        return out / w.sum()

    P = period
    if P is None:
        ps = np.arange(0.30, 0.75, 0.00005)
        P = ps[int(np.argmax(coh(ps)))]
        fine = np.arange(P - 0.0001, P + 0.0001, 0.000005)
        cf = coh(fine)
        P = float(fine[int(np.argmax(cf))])
        if cf.max() < 0.35:
            return None
        bpm = 60.0 / P
        if abs(bpm - round(bpm * 2) / 2) < 0.04:
            P = 60.0 / (round(bpm * 2) / 2)
    z = (w * np.exp(4j * np.pi * t / P)).sum()
    ph8 = (np.angle(z) / (2 * np.pi)) % 1.0 * (P / 2)
    k = hits[hits[:, 1] >= 0.7]
    tk, wk = k[:, 0] / fps, k[:, 1] ** 3
    on = [float(np.sum(wk * (np.abs(((tk - ph8 - c * P / 2 + P / 2) % P) - P / 2) < 0.05))) for c in (0, 1)]
    step = P if max(on) >= 1.5 * min(on) else P / 2
    return P, (ph8 + (0.0 if on[0] >= on[1] else P / 2)) % step, step


class Beats:
    """Where a song's beats are: offset(t) is how far moment t (seconds) is from the nearest beat, on(t, tol) whether it
    is within tol of one. The one question the drop finder (_drops_from, on its drum hits) and the picture (gl.hit_table,
    on its own) ask; each asks it of its own drums' beat (beat_map). Where nothing steady says where the beats are, every
    moment is on one: the beat then decides nothing, and the transients alone do.

    grid  : the song's one steady beat, _beat_grid's (period, phase, step), or None.
    pieces: None for a steady song (the grid holds everywhere: the answers are the grid's, as they always were). For a
            song whose tempo moves, each window's own beat, [(centre, period, phase, step) or None], MAP_STEP apart from
            `start`: a moment takes the window centred nearest it, and a window with no clear beat of its own (None)
            says nothing."""

    def __init__(self, grid, pieces=None, start: float = 0.0):
        self.grid, self.pieces, self.start = grid, pieces, start

    def offset(self, t):
        """Seconds from t to the nearest beat, signed (t later: positive); None where the beat is not known (an array:
        NaN there)."""
        if self.pieces is None:
            if self.grid is None:
                return None
            _, ph, step = self.grid
            return ((np.asarray(t, np.float64) - ph + step / 2) % step) - step / 2
        tt = np.asarray(t, np.float64)
        k = np.clip(np.rint((tt - self.start) / MAP_STEP).astype(np.int64), 0, len(self.pieces) - 1)
        known = np.array([p is not None for p in self.pieces])
        ph = np.array([p[2] if p else 0.0 for p in self.pieces])[k]
        step = np.array([p[3] if p else 1.0 for p in self.pieces])[k]
        d = np.where(known[k], ((tt - ph + step / 2) % step) - step / 2, np.nan)
        if np.ndim(t):
            return d
        return None if np.isnan(d) else float(d)

    def on(self, t, tol: float):
        """t is within tol of a beat (always, where the beat is not known). t a number or an array."""
        d = self.offset(t)
        if d is None:
            return np.ones(np.shape(t), bool) if np.ndim(t) else True
        if np.ndim(t):
            return np.isnan(d) | (np.abs(np.nan_to_num(d)) <= tol)
        return bool(abs(float(d)) <= tol)


ARRIVAL_ONSET = True             # _drops_from: a drop moved to a bigger arrival starts where that arrival begins
NEW_GAP = 5.0                    # _drops_from: seconds of other music before a later bright drop that make it main
SOFT_RETURNS = True              # _drops_from: dark returns between the drops are soft drops (soft_returns)
CHORUS_REPEAT = True             # _drops_from: a bass-light chorus that repeats a drop found is a drop (choruses)
RETURNS_INSIDE = True            # _drops_from: the music back after a break of BREAK_S inside a drop is soft (returns_inside)
MID_BANDS = (lambda c: (c >= 250.0) & (c <= 4000.0))(np.geomspace(30.0, 16000.0, N_BANDS + 2)[1:-1])   # spec's melody bands
BREAK_S = 1.0                    # returns_inside: a break inside a drop at least this long (s) is a return, not a dip
PRE_DARK = -3.0                  # _drops_from: a pre-drop makes the drop after it main only when darker than this (dB)
PLATEAU_ARRIVAL = True           # _drops_from: out of near silence straight to the plateau is an arrival (the scan)
LIFTS = True                     # _drops_from: a sustained lift inside a drop is a soft drop (lifts)
LIFT_BASS = -0.7                 # lifts: how far the bass steps back (dB)
LIFT_GAP = 7                     # lifts: at least this far (s) from any other drop's start
MAP_WIN, MAP_STEP = 12.0, 4.0    # the local beat is measured over windows this long (s), this far apart
MAP_HITS = 20                    # ... holding at least this many hits (of strength 0.6 and up)
_MAPS: dict = {}                 # beat_map's answers by the hits they came from


def beat_map(hits, fps) -> Beats:
    """The beat of these drum hits (rows of frame, strength, ...) at fps, for any moment of the song (Beats), each answer
    kept (the last 16; the drop finder and every look of a song ask again).

    A steady song (all 38 of December 2026: one fixed tempo each) keeps its one grid (_beat_grid) everywhere, so its
    answers are the grid's as they always were. The tempo is taken to move when, in windows of MAP_WIN seconds every
    MAP_STEP, at least two that hold a clear beat do not sit on that grid: their eighth notes drift from it by more than
    25 ms, or they hold a beat of another period much better than the grid's. Then each window has its own beat
    (_local_beats): its period from a scan near the window before's (a half or double tempo is not taken for a change),
    its phase where its hard hits are, kept on the same eighth as the window before unless its own hits say clearly
    otherwise. A window with too few hits or no clear beat says nothing: there the transients alone decide. Nothing is
    ever added on a beat where there is no hit: the map only says where the beats are."""
    hits = np.asarray(hits)
    key = (hashlib.sha1(np.ascontiguousarray(hits).tobytes()).hexdigest(), hits.shape, hits.dtype.str, fps)
    if key not in _MAPS:
        if len(_MAPS) >= 16:
            _MAPS.pop(next(iter(_MAPS)))
        _MAPS[key] = _beat_map_of(hits, fps)
    return _MAPS[key]


def _coherence(t, w, ps, origin=0.0):
    """How well hits at t (weights w) line up on the eighth notes of each period in ps: 0..1, and the eighth's phase."""
    z = (w[None, :] * np.exp(4j * np.pi * (t[None, :] - origin) / np.asarray(ps, np.float64)[:, None])).sum(1)
    return np.abs(z) / max(float(w.sum()), 1e-9), z


def _beat_map_of(hits, fps) -> Beats:
    G = _beat_grid(hits, fps) if len(hits) else None
    h = hits[hits[:, 1] >= 0.6] if len(hits) else hits
    if len(h) < 40:
        return Beats(G)
    t, w = h[:, 0] / fps, np.minimum(h[:, 1], 1.5)
    start = float(t[0] + MAP_WIN / 2)
    centres = np.arange(start, max(float(t[-1]) - MAP_WIN / 2, start) + 1e-9, MAP_STEP)
    if G is not None:                                            # a steady song: every clear window sits on the grid
        P, ph, _ = G
        off, full = 0, np.arange(0.30, 0.75, 0.001)
        for c in centres:
            sel = np.abs(t - c) < MAP_WIN / 2
            if sel.sum() < MAP_HITS:
                continue
            (sg,), (z,) = _coherence(t[sel], w[sel], [P], ph)
            if sg >= 0.35:                                       # its eighths drift off the grid's
                off += abs(np.angle(z) / (2 * np.pi) * P / 2) > 0.025
                continue
            coh = _coherence(t[sel], w[sel], full, c)[0]         # or it holds another tempo (not a half or double of it)
            j = int(np.argmax(coh))
            other = min(abs(full[j] / P - r) for r in (0.5, 2.0 / 3.0, 1.0, 1.5, 2.0)) > 0.03
            off += bool(coh[j] >= 0.65 and coh[j] >= sg + 0.25 and other)   # clearly: a dotted pattern measures 0.6
        if off < 2:
            return Beats(G)
    pieces = _local_beats(hits, fps, t, w, centres, G)
    for i, p in enumerate(pieces):                               # a window's beat counts when a neighbour's agrees
        near = [q for q in pieces[max(i - 1, 0):i] + pieces[i + 1:i + 2] if q is not None]
        if p is not None and not any(abs(q[1] / p[1] - 1.0) < 0.04 for q in near):
            pieces[i] = None
    if not any(p is not None for p in pieces):
        return Beats(G)
    return Beats(G, pieces, start)


def _local_beats(hits, fps, t, w, centres, G) -> list:
    """Each window's own beat for beat_map: (centre, period, phase, step), or None where it has none clear."""
    k = hits[hits[:, 1] >= 0.7]
    tk, wk = k[:, 0] / fps, k[:, 1] ** 3
    pieces, prev = [], None
    for c in centres:
        sel = np.abs(t - c) < MAP_WIN / 2
        if sel.sum() < MAP_HITS:
            pieces.append(None)
            continue
        ref = prev[1] if prev else (G[0] if G else None)
        ps = np.arange(0.88 * ref, 1.12 * ref, 0.0005) if ref else np.arange(0.30, 0.75, 0.0005)
        coh = _coherence(t[sel], w[sel], ps, c)[0]
        if coh.max() < 0.35 and ref:                             # nothing near the last tempo: anywhere, no octave jumps
            ps = np.arange(0.30, 0.75, 0.0005)
            coh = _coherence(t[sel], w[sel], ps, c)[0]
            near = np.array([min(abs(p / ref - r) for r in (0.5, 2.0 / 3.0, 1.0, 1.5, 2.0)) for p in ps]) < 0.03
            octave = np.where(near, coh, 0.0)
            if octave.max() >= 0.8 * coh.max():
                coh = octave
        if coh.max() < 0.5:                                      # no clear beat of its own: it says nothing
            pieces.append(None)
            continue
        P = float(ps[int(np.argmax(coh))])
        fine = np.arange(P - 0.0005, P + 0.0005, 0.00002)
        cf, zf = _coherence(t[sel], w[sel], fine, c)
        P = float(fine[int(np.argmax(cf))])
        ph8 = c + (np.angle(zf[int(np.argmax(cf))]) / (2 * np.pi)) % 1.0 * (P / 2)
        selk = np.abs(tk - c) < MAP_WIN / 2
        on = [float(np.sum(wk[selk] * (np.abs(((tk[selk] - ph8 - e * P / 2 + P / 2) % P) - P / 2) < 0.05))) for e in (0, 1)]
        if G is not None:                                        # beat or eighth: the song's choice, not each window's
            step = P if G[2] > 0.75 * G[0] else P / 2
        else:
            step = P if max(on) >= 1.5 * min(on) else P / 2
        ph = (ph8 + (0.0 if on[0] >= on[1] else P / 2)) % step
        # Which eighth is the beat: the one it was on so far, at this tempo (the window before's, else the song's grid's);
        # after a jump in tempo, where the hard hits are.
        ref = prev if prev and abs(P / prev[1] - 1.0) < 0.06 else \
            (c, G[0], G[1], G[2]) if G is not None and abs(P / G[0] - 1.0) < 0.03 else None
        if ref and step == P:
            was = ref[2] + np.round((c - ref[2]) / ref[3]) * ref[3]          # its beat nearest this window's centre
            d = ((ph - was + step / 2) % step) - step / 2
            if abs(d) > step / 4:
                ph = (ph + P / 2) % step
        prev = (float(c), P, float(ph), float(step))
        pieces.append(prev)
    return pieces


def picture_beats(h: Heard) -> Beats:
    """The beat of the picture's drum hits (gl.hit_table's), worked out on RATE's frames: the same for every video."""
    hits = h.hits.copy()
    hits[:, 0] = frames_at(h.hits[:, 0], FINE, RATE)
    return beat_map(hits, RATE) if len(hits) else Beats(None)


def _drop_starts(secs, hits, pw, freqs, fps, pins=None):
    """The song's drops, [(start, end, main)] in frames: each starts on the very hit the drop begins on. main: it is a
    main drop and gets the ring; the others ("soft drops": a pre-drop, the same drop back after a short break, a step
    up inside a drop) only flash.

    secs: the loud sections the energy curve found (_find_drops), frames. pins: the song's drops by ear, see below.
    """
    return _drops_from(secs, hits, *_drop_curves(pw, freqs), fps, pins)


def _drop_curves(pw, freqs) -> tuple:
    """_drops_from's four curves from the power spectrum, dB per frame: loudness (A-weighted), bass (45-160 Hz), sub-bass
    (30-70 Hz) and highs (5-16 kHz)."""
    pl = 10 * np.log10((pw * _aweight(freqs)).sum(1) + 1e-12)                                  # loudness (A-weighted)
    band = lambda lo, hi: 10 * np.log10(pw[:, (freqs >= lo) & (freqs < hi)].mean(1) + 1e-12)   # noqa: E731
    return pl, band(45, 160), band(30, 70), band(5000, 16000)


def _drops_from(secs, hits, pl, bs, sub, air, fps, pins=None, grid="auto", trace=None, evidence=None, spec=None, kept=None):
    """_drop_starts on its four curves, dB per frame: pl loudness, bs the bass (45-160 Hz), sub the sub-bass (30-70 Hz),
    air the highs (5-16 kHz).

    What a drop is, measured on the owner's verdicts on every drop of every song (2026-12-08, two rounds: 78 main drops
    and 11 soft ones in the 38 songs). With no song pinned the rules below find 75 of the 78 main drops, 74 of them with
    their ring, and put two rings where the list has no main drop (both in Weightless); the detector before them, with
    eight songs pinned, found 37 (tools/drop_score.py):
      - It is on the beat (beat_map: the song's grid, or each stretch's own where the tempo moves), and it is a hard
        hit: a kick, or a snare or crash the bass comes in under.
      - The sub-bass arrives with it: in the third of a second after the hit the sub-bass is at the level it keeps for
        the next seconds, and before the hit it was lower. This is what the ear calls "the drop": of the hits of a
        fill, the kicks before the drop have no sub-bass yet ("it picked the low sound before the big drop"), and a
        kick a beat after it is "too late". When the sub-bass was there before (a rumble, a riser), the loudness has
        to step up instead, by 3 dB, to the plateau.
      - Before it comes a breath: near silence, or the bass cut out (a build-up has no bass).
      - The seconds after it are loud (within 5 dB of the song's loud plateau, by A-weighted loudness) and have bass.
    Such a hit is an "opening". A loud section starts at its first opening (searched 4 s either side of the energy
    curve's edge, which is early when the build-up is loud and late when the drop starts quietly). Then:
      - If the music stops and starts again within 3 s, the second start is the drop (Tidal Ascent 1:08.6).
      - If a later opening within 20 s is a bigger arrival (2 dB more sub-bass than the stretch between, or 2 dB louder
        when that stretch was well under the plateau), it is the drop, and the stretch before it was its build-up
        (Nova Horizon, Sea of Glass) or, when it was a section of its own at drop level, a pre-drop: a soft drop
        (Unwavering 0:39 before 0:50, "a pre drop (soft drop)"). It starts where that arrival begins: at an opening up
        to a second before it that brings 6 dB more of the sub-bass (Nova Horizon 2:20.08, not the louder hit after it
        at 2:20.52; ARRIVAL_ONSET).
      - A breakdown inside the section ends the drop (5 s well under it, or the bass gone 3 s, or the sub-bass gone
        4 s: a build-up); the next opening after it starts a new one. An opening 12 s or more into a drop that is
        2 dB louder than the 9 s before it is a step up: a soft drop ("a soft drop at 2:03").
      - A kick that opens a plateau well above the 9 s before it, where the energy curve found nothing, is a drop too
        (Valkyrie Ascent's two).
      - Main or soft. The song's first drop is main. A later one is main when it is bright (its highs within 2.7 dB
        of the song's bright level: of the owner's 40 later main drops the darkest is at -2.2, and a section with
        drums and bass that is darker than -3 is what they call a soft drop: Skyward 1:22, Feather Light 1:42) AND
        it is a new arrival: at least NEW_GAP (5) s of other music came before it (it was 8: Velvet Eclipse 1:19.7,
        back after 5.6 s, is a main drop), or it follows its own pre-drop, or it is 2.5 dB louder than the drop
        before it (Aetheric Horizon 1:23, back after 4 s and twice as big; a step up that much louder likewise,
        Unbroken 1:42). The same drop back after a short break is soft. A short section that runs straight into a
        bigger one is that one's pre-drop (a soft drop, if the sub-bass arrives with it) or its build-up (nothing).
      - A dark return between the drops, which the sections above have no drop for, is a soft drop (soft_returns,
        SOFT_RETURNS: Skyward 1:22, Feather Light 1:42, Beyond Gravity 1:26). The weakest of these rules: on the
        held-out songs of tools/drop_score.py it found no soft drop and one that is none.
      - A chorus with little bass that repeats a drop found is a drop of its own (choruses, CHORUS_REPEAT: Weightless
        0:41, "a drop with no bass at all", whose next 8 s repeat a later drop's), and the bassier section after it is
        then its return (no ring at 0:54.9).
      - The music back after a break of a second or more inside a drop is a soft drop (returns_inside,
        RETURNS_INSIDE: Unseen (Halloween Edition) 1:09.4 and 2:10.3).
      - A pre-drop makes the drop after it main only when it is darker than PRE_DARK (-3 dB, the soft-drop line above):
        one as bright as a drop is that drop, and what follows is it back (Weightless 1:24.0 after 1:08.6 at -2.7;
        Unwavering's, Cosmic's and Before We Fall's are -3.3 to -4.7).
      - Out of near silence (the 1.5 s before it reach -30 dB) straight to the song's plateau (within 1.5 dB) is an
        arrival even with no 3 dB rise over the 9 s before (PLATEAU_ARRIVAL: Before We Fall 1:06.5).
      - A sustained lift inside a drop is a soft drop (lifts, LIFTS: louder, brighter, the bass stepping back, another
        spectrum: Unseen (Halloween Edition) 1:01.7, 2:01.7, 2:24.9; it also fires on four lifts the owner's lists leave
        out, no ring on any).
    Every drop found comes with how sure the finder is (doubt; evidence): a review flag, not a probability.
    2026-12-14, on the 37 songs found of the owner's 38 (FLAC files; tools/drop_score.py, the lists of config.toml and
    the app's own): 74 of 76 main drops found, all 74 with their ring, 3 rings where the list has no main drop, 12 of
    15 soft drops (24 predicted); the same at every frame rate.
    A drop's gesture is taken from its first onset: a kick a sixteenth before the beat with the bass already coming in
    is where it starts (Above the Clouds: "0:51.1 is perfect", 0.09 s before the beat).

    Known limits: which of two similar arrivals a listener calls the main drop is a matter of the tune, not of the
    levels (Weightless 0:41, a drop with no bass at all; Nova Horizon's second build-up measures like Gold to Silver's
    drop), so the owner's list, when there is one, is the truth:
    pins: config.toml [drops], the song's whole list. A number is a main drop, "113.0 soft" a soft one. Each starts at
    that very time (placed by ear, snapped in the editor or typed to the millisecond: a saved time is the truth, no hit
    near it is looked for), and runs to the end of the loud section it is in, or to the first breakdown, and always ends
    before the next one. A pinned drop comes back as (start, end, main, its time in seconds, its start in whole 1/EXACT s).
    kept: the drops of the list that are still the finder's own as it found them ({millisecond in the list: (start tick,
    end tick, the next found drop's start tick or None)}, the snapshot saved when its drops were accepted: preview.
    kept_drops). Such a drop starts on its tick, not its millisecond; and while the drop after it is still that one (or
    none follows, as none did), it ends where the finder ended it. Any other is worked out as above: accepting the
    finder's drops changes nothing in the picture, and an edit changes only the drop edited and the one before it.
    trace: a list to append what was weighed to (tools/drop_score.py --trace): each candidate hit with its numbers and
    why it was or was not an opening, each section's decisions, each drop with why it is main or soft.
    evidence: a dict to fill with each drop found's (start frame -> (confidence, reason)) (doubt): ("check", "Two
    possible starts"), or (None, None) when the finder is sure. Never for a list by ear."""
    n = len(pl)
    cs = np.concatenate([[0.0], np.cumsum(10 ** (pl / 10))])
    cu = np.concatenate([[0.0], np.cumsum(10 ** (sub / 10))])
    idx = np.arange(n)

    def m(a, b):                                                 # loudness of frames [a, b), dB
        a, b = max(int(a), 0), min(int(b), n)
        return 10 * np.log10((cs[b] - cs[a]) / max(b - a, 1) + 1e-12)

    def ms(a, b):                                                # sub-bass of frames [a, b), dB
        a, b = max(int(a), 0), min(int(b), n)
        return 10 * np.log10((cu[b] - cu[a]) / max(b - a, 1) + 1e-12)

    def cmean(k):
        lo, hi = np.clip(idx - k, 0, n), np.clip(idx + k, 0, n)
        return 10 * np.log10((cs[hi] - cs[lo]) / np.maximum(hi - lo, 1) + 1e-12)

    one = np.ones(fps) / fps
    L4, Lc = cmean(fps // 8), cmean(fps)                         # a quarter second, and two seconds
    T = np.percentile(Lc, 95)                                    # the song's loud plateau
    w = 15                                                       # bass floor: the 20th percentile over half a second
    bfl = np.percentile(np.lib.stride_tricks.sliding_window_view(np.pad(bs, w, mode="edge"), 2 * w + 1), 20, axis=1)[:n]
    bf1 = np.convolve(bfl, one, mode="same")
    B = np.percentile(bf1, 95)
    Bb = np.percentile(np.convolve(bs, one, mode="same"), 95)    # the song's loud bass level,
    Sb = np.percentile(np.convolve(sub, one, mode="same"), 95)   # and sub-bass level
    breath = (L4 - T) + 0.5 * np.minimum(bfl - B, 0.0)           # quiet, or the bass cut out: both count
    s3 = np.convolve(sub, np.ones(18) / 18, mode="same")         # sub-bass over 0.3 s,
    s60 = 10 * np.log10(np.convolve(10 ** (sub / 10), one, mode="same") + 1e-12)   # and over a second
    ca = np.concatenate([[0.0], np.cumsum(10 ** (air / 10))])
    cb = np.concatenate([[0.0], np.cumsum(10 ** (bs / 10))])
    Ab = np.percentile(np.convolve(air, one, mode="same"), 95)   # the song's bright level
    G = beat_map(hits, fps) if isinstance(grid, str) else grid
    beats = G if isinstance(G, Beats) else Beats(G or None)

    def bright(a, b):                                            # the highs of frames [a, b) against it, dB
        a, b = max(int(a), 0), min(int(b), n)
        return 10 * np.log10((ca[b] - ca[a]) / max(b - a, 1) + 1e-12) - Ab

    def onbeat(j):
        return beats.on(j / fps, 0.045)

    strong = [(int(j), float(s), float(lo)) for j, s, _, lo in hits if s >= 0.7 and 2 * fps < j < n - 5 * fps]
    cache = {}

    def F(j):                                                    # what the hit at frame j opens, in dB against the song's levels
        if j in cache:
            return cache[j]
        w0 = max(j - 3 * fps, 0)
        br = float(breath[w0:max(j - 1, w0 + 1)].min())
        A05, A1, F4, B1 = m(j, j + fps // 2) - T, m(j, j + fps) - T, m(j, j + 4 * fps) - T, m(j - fps, j) - T
        SUBa, SUBb = float(sub[j + 2:j + 20].mean() - Sb), float(sub[max(j - 30, 0):j - 2].mean() - Sb)
        SUBp = float(np.percentile(s3[j:j + 4 * fps], 75) - Sb)  # the sub-bass level the next 4 s keep
        MB = float(np.median(bs[j:j + 4 * fps]) - Bb)
        FB = float(np.percentile(bs[j + 3:j + 27], 20) - Bb)
        BFb = float(bfl[max(j - fps, 0):max(j - 3, 1)].mean() - B)
        sub_in = SUBa >= -8.0 and SUBp >= -8.0 and (SUBa >= SUBp - 4.0 or (SUBa >= SUBp - 7.0 and A05 >= F4 - 1.5))
        bass = FB >= MB - 8.0 and MB >= -8.0
        arrives = SUBa - SUBb >= 5.0 or FB - BFb >= 8.0 or (max(A05, A1) - B1 >= 3.0 and A1 >= F4 - 3.0)
        ok = (br <= -12.0 or SUBa - SUBb >= 10.0) and F4 >= -5.0 and sub_in and bass and arrives
        cache[j] = f = dict(ok=ok, F4=F4, B1=B1, SUBa=SUBa, SUBb=SUBb, br=br, A05=A05, A1=A1,
                            bass_light=not (sub_in and bass) and (br <= -12.0 or SUBa - SUBb >= 10.0) and F4 >= -5.0 and arrives)
        if trace is not None:
            why = [r for r, bad in (("no breath before", not (br <= -12.0 or SUBa - SUBb >= 10.0)), ("not loud after", F4 < -5.0),
                                    ("no sub-bass", not sub_in), ("no bass", not bass), ("nothing arrives", not arrives)) if bad]
            _note(j, "candidate", dip=br, sub_in=SUBa - SUBb, loud=F4, step=max(A05, A1) - B1, bright=bright(j, j + 8 * fps),
                  rise4=m(j, j + 4 * fps) - m(j - 4 * fps, j - fps // 4), sub4=ms(j, j + 4 * fps) - ms(j - 4 * fps, j - fps // 4),
                  gap15=float(breath[max(j - 3 * fps // 2, 0):max(j - 1, 1)].min()), why=", ".join(why) or "an opening")
        return f

    def _note(j, what, **kw):
        """A line of the trace: the moment, what happened there, the numbers it was decided on."""
        s = next((round(x, 2) for jj, x, _ in strong if jj == j), None)
        d = beats.offset(j / fps)
        kw = {k: v.item() if isinstance(v, np.generic) else v for k, v in kw.items()}
        trace.append({"t": round(j / fps, 3), "what": what, "hit": s, "beat_ms": None if d is None else round(1000 * float(d)),
                      **{k: (round(v, 1) if isinstance(v, float) else v) for k, v in kw.items()}})

    def openings(w0, w1):
        if trace is not None:
            for j, s, lo in strong:
                if w0 <= j < w1 and not onbeat(j) and j not in noted:
                    noted.add(j)
                    _note(j, "candidate", why="off the beat")
        return [j for j, s, lo in strong if w0 <= j < w1 and onbeat(j) and F(j)["ok"]]

    noted = set()

    def first_onset(j):
        for jj, s, lo in strong:
            if j - 8 <= jj < j - 2 and lo >= 0.6 and bs[jj:j].max() >= Bb - 12.0:
                return jj
        return j

    def settle(j):                                               # the music stops and starts again right after: that is the drop
        for jj in openings(j + 9, j + 3 * fps):
            if F(jj)["B1"] <= F(jj)["F4"] - 4.5 and F(jj)["SUBb"] <= -15.0:
                j = jj
        return first_onset(j)

    def arrival(jj):                                             # where the arrival jj is part of begins: an opening up to a
        if not ARRIVAL_ONSET:                                    # second before it that brings far more of the sub-bass
            return jj
        here = F(jj)["SUBa"] - F(jj)["SUBb"]
        return next((j2 for j2 in openings(jj - fps, jj) if F(j2)["SUBa"] - F(j2)["SUBb"] >= here + 6.0), jj)

    def lvl(x, y):
        return float(np.median(Lc[x:y]) - T) if y > x else -99.0

    def breakdown(j, b):
        ref = float(np.median(Lc[j:min(j + 8 * fps, b)]))
        r1 = r2 = r3 = 0
        for e in range(j + 8 * fps, b):
            r1 = r1 + 1 if Lc[e] < ref - 4.0 else 0
            r2 = r2 + 1 if bf1[e] < B - 20.0 else 0
            r3 = r3 + 1 if s60[e] < Sb - 8.0 else 0
            if r1 >= 5 * fps:
                return e - r1 + 1
            if r2 >= 3 * fps:
                return e - r2 + 1
            if r3 >= 4 * fps:
                return e - r3 + 1
        return None

    def gain(j, jj):                                             # is jj a bigger arrival than the stretch since j?
        x0, x1 = j + fps // 2, jj - fps
        if jj - j < 3 * fps or breath[jj - int(1.5 * fps):jj].min() > -12.0:
            return False
        y1 = min(jj + 8 * fps, n)
        return ms(jj, y1) - ms(x0, x1) >= 2.0 or (m(jj, y1) - m(x0, x1) >= 2.0 and m(x0, x1) - T <= -3.5)

    def real(j, b):                                              # a section of its own at drop level, the sub-bass arriving with it: not a build-up
        return b - j >= 6 * fps and m(j, min(j + 8 * fps, b)) - T >= -2.5 and F(j)["SUBa"] - F(j)["SUBb"] >= 5.0

    if pins is not None:                                         # [] (placed in the app): this song has no drops
        kept = kept or {}
        want = sorted((ms_of(str(x).lower().replace("soft", "").strip()), "soft" not in str(x).lower()) for x in pins)
        # each from its own milliseconds (a tie: the later tick), or the finder's own tick when it is kept as found
        starts = [(kept[q][0], True) if q in kept else (frame_at(q, 1000, fps), False) for q, _ in want]
        out = []
        for k, ((q, main), (a, as_found)) in enumerate(zip(want, starts)):
            if not 0 <= a < n - 2 * fps:                         # (from the very first tick: what the api takes, the engine draws)
                continue
            after = starts[k + 1] if k + 1 < len(want) else None
            nxt = after[0] if after else n
            if as_found and kept[q][2] == (None if after is None else after[0] if after[1] else "placed"):
                b = min(kept[q][1], n)                           # the same drop after it as when found: its own end
            else:
                inside = next((sb for sa, sb in secs if sa - 4 * fps <= a < sb), None)
                b = min(inside if inside is not None else a + 60 * fps, nxt - fps, n)
                b = (breakdown(a, b) if b > a + 8 * fps else None) or b       # (a breakdown is looked for from 8 s in)
                b = min(max(b, a + 4 * fps), max(nxt - fps // 4, a + fps), n)
            out.append((a, b, main, q / 1000, a * (EXACT // RATE) if as_found else q * (EXACT // 1000)))
        return out

    found, todo = [], [(a, b, "edge") for a, b in secs]          # found: (start, end, kind)
    while todo:
        a, b, kind = todo.pop(0)
        j = a
        if kind == "edge":                                       # a section of the energy curve: its first opening
            c = openings(a - 4 * fps, max(min(a + 4 * fps, b - 4 * fps), a + fps))
            if not c:                                            # none at the edge: the strongest kick there, then the first opening inside
                near = [(abs(jj - a) / fps - 0.5 * s, jj) for jj, s, lo in strong if lo >= 0.6 and abs(jj - a) <= 0.4 * fps]
                j = min(near)[1] if near else a
                c = openings(j + fps, min(j + 32 * fps, b - 6 * fps))
            if c:
                j, kind = settle(c[0]), "open"
            if trace is not None:
                _note(j, "section", edge=a / fps, kind=kind, why="its first opening" if c else "no opening near its edge")
            moved = True
            while moved:                                         # the real drop may come later: after a pre-drop or a loud build-up
                moved = False
                for jj in openings(j + 3 * fps, min(j + 20 * fps, b - 6 * fps)):
                    if gain(j, jj):
                        jj = arrival(jj)                         # not a louder hit after the arrival: where it began
                        if kind == "open" and real(j, jj - fps // 2):
                            found.append((j, jj - fps // 2, "pre"))
                        if trace is not None:
                            _note(jj, "moved", before=j / fps, why="a bigger arrival" + (" after a pre-drop" if kind == "open" and real(j, jj - fps // 2) else ""))
                        j, kind, moved = settle(jj), "open", True
                        break
        e = breakdown(j, b)
        up = next((jj for jj in openings(j + 12 * fps, (e or b) - 8 * fps) if breath[jj - int(1.5 * fps):jj].min() <= -12.0
                   and m(jj, jj + 8 * fps) - m(jj - 9 * fps, jj - fps) >= 2.0), None)
        if up is not None:                                       # the drop steps up ("UP": by so much that it is a drop of its own)
            todo.insert(0, (settle(up), b, "UP" if m(up, up + 8 * fps) - m(up - 9 * fps, up - fps) >= 2.5 else "up"))
            if trace is not None:
                _note(up, "step up", by=m(up, up + 8 * fps) - m(up - 9 * fps, up - fps))
            b = up - fps // 2
        elif e is not None:                                      # it runs through a breakdown: the next drop starts after it
            nxt = openings(e, b - 8 * fps)
            if trace is not None:
                _note(e, "breakdown", next=None if not nxt else nxt[0] / fps)
            if nxt:
                todo.insert(0, (settle(nxt[0]), b, "open"))
            b = e
        if b - j >= 6 * fps:
            found.append((j, b, kind))
    spans = sorted((a, b) for a, b, _ in found)
    for j0 in openings(20 * fps, n - 12 * fps):                  # arrivals the energy curve has no section for
        j = settle(j0)
        if any(a - 3 * fps <= x <= b + 2 * fps for a, b in spans for x in (j0, j)):
            continue
        y1 = j + 8 * fps
        plateau = (PLATEAU_ARRIVAL and float(breath[max(j - 3 * fps // 2, 0):max(j - 1, 1)].min()) <= -30.0
                   and F(j)["F4"] >= -1.5)                       # out of near silence (in the 1.5 s before), straight to the top
        if m(j, y1) - T >= -2.5 and (m(j, y1) - m(j - 9 * fps, j - fps) >= 3.0 or ms(j, y1) - ms(j - 9 * fps, j - fps) >= 5.0 or plateau):
            after = sorted(x for x in found if x[0] > j)
            lim = (after[0][0] if after else n) - fps
            e = breakdown(j, lim)
            if e is None and after:
                if gain(j, after[0][0]):
                    continue                                     # the build-up of the drop after it
                found.remove(after[0])                           # the same section, going on after a short cut
                e = after[0][1]
            e = e or lim
            if e - j >= 8 * fps:
                found.append((j, e, "scan"))
                spans = sorted((a, b) for a, b, _ in found)
                if trace is not None:
                    _note(j, "section", kind="scan", why="an arrival the energy curve has no section for")
    def soft_returns(found):
        """Dark returns the sections above found no drop for ("a section with drums and bass that is darker than -3 is
        what they call a soft drop"): an opening 6 s or more from every drop (and not inside one) whose next 8 s are dark
        (4.5 dB under the song's bright level) and loud (within 3.5 dB of its plateau), and up on the bars before it
        (1 dB louder over the next 4 s and 8 s, 2 dB more sub-bass): sustained, not a fill. A return: the music went on
        through the break (its dip stays above -24 dB); a dark start out of near silence is a new section, which the
        owner hears as a main drop as often as no drop at all, and is left alone. The first of a run; it runs to the next
        breakdown or drop, 30 s at most."""
        out = []
        for j in openings(20 * fps, n - 12 * fps):
            if any(a - 6 * fps <= j <= b for a, b, _ in found + out) or F(j)["br"] <= -24.0:
                continue
            before = (j - 4 * fps, j - fps // 4)
            if bright(j, j + 8 * fps) > -4.5 or F(j)["F4"] < -3.5:
                continue
            if m(j, j + 4 * fps) - m(*before) < 1.0 or m(j, j + 8 * fps) - m(*before) < 1.0 or ms(j, j + 4 * fps) - ms(*before) < 2.0:
                continue
            lim = min(min([a for a, _, _ in found if a > j], default=n) - fps, j + 30 * fps, n)
            e = breakdown(j, lim) or lim
            if e - j >= 6 * fps:
                out.append((j, e, "soft"))
                if trace is not None:
                    _note(j, "section", kind="soft", why="a dark return, rising over the bars before it")
        return out

    def doubt(a, kind, main, flip=None, gap=None):
        """How sure the finder is of the drop it starts at a, from what it was found on: (None, None) when it is sure, else
        ("check", why). When and whether are weighed apart. Its start: another opening within 3 s before or a second
        after with a sub-bass arrival nearly as big; a start that only just passed as an opening; no clear beat there.
        Its kind: a dark return (soft or nothing); a pre-drop, or a section starting within 4 s of the drop before
        (the same drop back, a step up: of these the owner's list keeps fewer than half as the finder has them); flip,
        how far its main/soft decision is from going the other way, in each rule's own margin (0.7 dB of brightness,
        1.5 s of break, 0.7 dB of level)."""
        if kind == "soft":
            return "check", "Soft drop or none"
        if kind == "chorus":
            return "check", "A chorus with little bass"
        f = F(a)
        here = f["SUBa"] - f["SUBb"]
        if any(abs(jj - a) > fps // 6 and F(jj)["SUBa"] - F(jj)["SUBb"] >= here - 6.0 for jj in openings(a - 3 * fps, a + fps + 1)):
            return "check", "Two possible starts"
        if kind == "pre":
            return "check", "Runs into the next drop"
        if gap is not None and gap < 4.0:
            return "check", "Right after another drop"
        if flip is not None and flip < 1.0:
            return "check", "Main and soft are close"
        if not f["ok"] or f["F4"] < -4.0:
            return "check", "A weak arrival"
        if beats.offset(a / fps) is None:
            return "check", "No clear beat"
        return None, None

    def pattern(j):                                              # the mid bands' movement over the 8 s from frame j
        x = spec[max(int(j), 0):int(j) + 8 * fps:4][:, MID_BANDS]
        if len(x) < 8 * fps // 4:
            return None
        x = x - x.mean(0)
        return x / (np.linalg.norm(x) + 1e-9)

    def repeats(j, ref):                                         # how well the 8 s from j repeat the 8 s from any of ref, 0..1
        best = 0.0
        for r in ref:
            p = pattern(r) if abs(r - j) >= 4 * fps else None
            for lag in range(-(fps // 2), fps // 2 + 1, 4) if p is not None else ():
                q = pattern(j + lag)
                best = max(best, float((p * q).sum())) if q is not None else best
        return best

    def choruses(found):
        """Bass-light choruses ("let repeated melodic sections support a bass-light chorus"): a hit on the beat that the
        sections above have no drop for, after a break (the 3 s before it reach -20 dB), loud after it (within 3 dB of the
        plateau), whose only fault as an opening is the bass, and whose next 8 s repeat a drop found (the mid bands'
        movement, 0.6 or more) is a drop: the same chorus as that drop, with little or no bass. Of the hits of the second
        that follows, the one with the biggest step up (Weightless 0:41.15, not the 0:40.72 before it)."""
        ref = [a for a, _, k in found if k not in ("pre", "up")]
        out = []
        for j, s, lo in strong:
            if not 20 * fps <= j <= n - 12 * fps or not onbeat(j) or any(a - 3 * fps <= j <= b for a, b, _ in found + out):
                continue
            f = F(j)
            if f["ok"] or not f["bass_light"] or f["br"] > -20.0 or f["F4"] < -3.0 or repeats(j, ref) < 0.6:
                continue
            run = [jj for jj, _, _ in strong if j <= jj <= j + fps and onbeat(jj)]
            jj = max(run, key=lambda x: max(F(x)["A05"], F(x)["A1"]) - F(x)["B1"])
            lim = min(min([a for a, _, _ in found if a > jj], default=n) - fps, n)
            e = breakdown(jj, lim) or lim
            if e - jj >= 6 * fps:
                out.append((jj, e, "chorus"))
                if trace is not None:
                    _note(jj, "section", kind="chorus", why="a chorus with little bass that repeats a drop", repeat=repeats(jj, ref))
        return out

    def returns_inside(out):
        """Returns after a short break inside a drop (the plan's second search, "inside a loud section"): an opening 8 s or
        more into a drop and 4 s or more before its end, after a break that reaches -30 dB in the 1.5 s before it and lasts
        BREAK_S (1 s) or more (the breath under -12 dB), loud after it (within 3 dB of the plateau): from there the drop
        goes on as a soft drop (its flash, no ring). The first of each drop. The owner's returns on Unseen (Halloween
        Edition) follow breaks of 1.1 and 2.6 s; the dips the music comes back from unmarked in other songs last 0.9 s
        at most (Fragments of Forever, The Infinite Inside, Subharmonic Horizon, Unspoken)."""
        def the_break(j):                                        # (its length, the level before it against after j), around
            w0 = max(j - 3 * fps // 2, 1)                        # the deepest breath of the 1.5 s before j
            low = w0 + int(np.argmin(breath[w0:j - 1]))
            s, e = low, low
            while s > j - 6 * fps and breath[s - 1] <= -12.0:
                s -= 1
            while e < j - 1 and breath[e + 1] <= -12.0:
                e += 1
            return (e - s + 1) / fps, m(j, j + 4 * fps) - m(s - 4 * fps, s)

        def cut_at(j):
            if float(breath[max(j - 3 * fps // 2, 0):j - 1].min()) > -30.0 or F(j)["F4"] < -3.0:
                return False
            length, louder = the_break(j)
            if trace is not None:
                _note(j, "candidate", why="a break inside a drop", brk=length, louder=louder, rise4=m(j, j + 4 * fps) - m(j - 4 * fps, j - fps // 4))
            return length >= BREAK_S

        res = []
        for a, b, main in out:
            cut = next((j for j in openings(a + 8 * fps, b - 4 * fps) if cut_at(j)), None)
            if cut is None:
                res.append((a, b, main))
                continue
            res += [(a, cut - fps // 4, main), (cut, b, False)]
            if evidence is not None:
                evidence[cut] = ("check", "A return inside a drop: soft or none")
            if trace is not None:
                _note(cut, "drop", kind="return", main=False, seconds=(b - cut) / fps, why="back after a short break inside a drop")
        return res

    def mbass(a, b):                                             # bass of frames [a, b), dB
        a, b = max(int(a), 0), min(int(b), n)
        return 10 * np.log10((cb[b] - cb[a]) / max(b - a, 1) + 1e-12)

    def lifted(j):
        """The 4 s after j against the 4 s before it, as a lift inside a drop: louder (1.3 dB), brighter (its highs
        0.9 dB up), the bass stepping back (0.7 dB down) and the spectrum clearly another (its shape, 0.008 off)."""
        w = 4 * fps
        if j - w < 0 or j + w > n or spec is None:
            return False
        sb, sa = spec[j - w:j].mean(0), spec[j:j + w].mean(0)
        shape = 1.0 - float(sb @ sa / (np.linalg.norm(sb) * np.linalg.norm(sa) + 1e-9))
        return (m(j, j + w) - m(j - w, j) >= 1.3 and bright(j, j + w) - bright(j - w, j) >= 0.9
                and mbass(j, j + w) - mbass(j - w, j) <= LIFT_BASS and shape >= 0.008)

    def lifts(out):
        """Sustained changes inside a drop (the plan: "sustained changes inside a loud section"): a hard hit on the beat 6 s
        or more into a drop or its return and 4 s or more before its end, 8 s or more from any other start, after which the
        music is lifted (lifted: the second half of a drop, a lead coming in) is a soft drop from there (no ring, its
        flash). The first of a run. Unseen (Halloween Edition) 1:01.7, 2:01.7 and 2:24.9."""
        starts = [a for a, _, _ in out]
        res = []
        for a, b, main in out:
            cut = next((j for j, s, lo in strong if a + 6 * fps <= j <= b - 4 * fps and onbeat(j)
                        and all(abs(j - x) >= LIFT_GAP * fps for x in starts) and lifted(j)), None)
            if cut is None:
                res.append((a, b, main))
                continue
            res += [(a, cut - fps // 4, main), (cut, b, False)]
            starts.append(cut)
            if evidence is not None:
                evidence[cut] = ("check", "A lift inside a drop: soft or none")
            if trace is not None:
                ref = [x for x, _, _ in out if x != a]
                _note(cut, "drop", kind="lift", main=False, seconds=(b - cut) / fps, why="the music lifted inside a drop",
                      dip=float(breath[max(cut - 3 * fps // 2, 0):cut].min()), repeat=repeats(cut, ref) if spec is not None else None)
        return res

    if SOFT_RETURNS:
        found += soft_returns(found)
    if CHORUS_REPEAT and spec is not None:
        found += choruses(found)
    found.sort()
    out, end, prev, plv, pbr, first = [], None, None, None, 0.0, True
    for i, (a, b, kind) in enumerate(found):
        if kind == "soft":                                       # a dark return between the drops: no ring, and it changes
            if trace is not None:                                # nothing of how the others are told apart
                _note(a, "drop", kind=kind, main=False, seconds=(b - a) / fps, bright=bright(a, min(a + 8 * fps, b)),
                      why="a dark return, rising over the bars before it")
            if evidence is not None:
                evidence[a] = doubt(a, kind, False)
            out.append((a, b, False))
            continue
        nx = next((x for x in found[i + 1:] if x[2] != "soft"), None)
        # (a chorus that repeats a drop is no build-up of the bassier section after it: it is the song's chorus)
        if kind not in ("pre", "up", "UP", "chorus") and nx is not None and nx[2] not in ("pre", "up", "UP") and nx[0] - b < 6 * fps:
            dl, dsb = lvl(nx[0], nx[1]) - lvl(a, b), ms(nx[0], nx[1]) - ms(a, b)
            if (b - a < 30 * fps and dl >= 1.5) or (b - a < 20 * fps and dsb >= 1.0 and dl + dsb >= 2.0):
                if not (kind == "open" and real(a, b)):
                    if trace is not None:
                        _note(a, "dropped", kind=kind, seconds=(b - a) / fps, why="the build-up of the drop after it")
                    continue                                     # a build-up
                kind = "pre"                                     # a section that runs straight into a bigger one is its pre-drop
        if a < 20 * fps and lvl(a, b) < -1.0 and kind != "pre":  # the intro is not a drop, unless it is as loud as one
            if trace is not None:
                _note(a, "dropped", kind=kind, seconds=(b - a) / fps, level=lvl(a, b), why="the intro")
            continue
        lv = lvl(a, b)
        br8 = bright(a, min(a + 8 * fps, b))
        led = prev == "pre" and pbr < PRE_DARK                   # after its own pre-drop (a dark one: a bright one is the drop)
        main = kind not in ("pre", "up") and (first or (br8 >= -2.7 and (
            a - end >= NEW_GAP * fps or led or kind == "UP" or lv >= plv + 2.5)))
        if trace is not None:
            why = ("a pre-drop" if kind == "pre" else "a step up" if kind == "up" else "the first drop" if first else
                   "too dark" if br8 < -2.7 else "a new arrival" if main else "back after a short break, no louder")
            _note(a, "drop", kind=kind, main=main, seconds=(b - a) / fps, level=lv, bright=br8,
                  gap=None if end is None else (a - end) / fps, why=why)
        if evidence is not None:
            flip = None
            if kind not in ("pre", "up") and not first:          # main/soft by brightness AND a new arrival: how near a flip
                mb = (br8 + 2.7) / 0.7
                ma = max(((a - end) / fps - NEW_GAP) / 1.5, (lv - plv - 2.5) / 0.7, 9.0 if led or kind == "UP" else -9.0)
                flip = min(mb, ma) if main else max(0.0, -mb) + max(0.0, -ma)
            evidence[a] = doubt(a, kind, main, flip, None if end is None else (a - end) / fps)
        out.append((a, b, main))
        end, prev, plv, pbr, first = b, kind, lv, br8, first and not main
    out = returns_inside(out) if RETURNS_INSIDE else out
    return lifts(out) if LIFTS else out


def _impulse(n, peaks, amp, fps, tau):
    """Instant-attack, exponential-decay envelope that peaks on the onset frame. Two onsets on one frame: the stronger."""
    imp = np.zeros(n, np.float32)
    np.maximum.at(imp, np.asarray(peaks, np.int64), np.asarray(amp, np.float32))
    k, v, out = np.exp(-1 / (fps * tau)), 0.0, np.empty(n, np.float32)
    for i in range(n):
        v = max(v * k, imp[i])
        out[i] = v
    return out


def _acc(n, peaks, amp, fps, ease=0.12):
    """Onset counter that eases +strength over `ease` s per onset: stepped-but-smooth motion."""
    m = max(1, int(ease * fps))
    ramp = np.linspace(0, 1, m + 1)
    step = np.diff(ramp * ramp * (3 - 2 * ramp))
    inc = np.zeros(n + m, np.float32)
    for p, a in zip(peaks, amp):
        inc[p:p + m] += step * a
    return np.cumsum(inc[:n]).astype(np.float32)


def _find_drops(e_fast, e_slow, fps, n):
    """Segment the song at intensity steps, then call the top tier of segments "drops".

    e_*: intensity ~0..1 (fast ~0.1 s, slow ~1 s smoothing). Songs here are loud most of the
    time, so "loud" is not enough: a drop is a segment within 0.15 of the song's most intense
    segment. A verse with bass under it stays "not a drop"; the section after it does not.
    """
    W = int(4 * fps)
    c = np.concatenate([[0.0], np.cumsum(e_slow)])
    i = np.arange(n)

    def mean(a, b):
        a, b = np.clip(a, 0, n), np.clip(b, 0, n)
        return (c[b] - c[a]) / np.maximum(b - a, 1)

    jump = mean(i, i + W) - mean(i - W, i)
    f = int(0.25 * fps)
    cf = np.concatenate([[0.0], np.cumsum(e_fast)])
    fine = (cf[np.clip(i + f, 0, n)] - 2 * cf[i] + cf[np.clip(i - f, 0, n)]) / f   # sharp-edge locator

    cuts, nb, r = [0], int(2 * fps), int(0.75 * fps)
    for j in np.flatnonzero(np.abs(jump) > 0.15):
        lo, hi = max(0, j - nb), min(n, j + nb + 1)
        if abs(jump[j]) < np.abs(jump[lo:hi]).max():
            continue                                             # not the local best
        w = fine[max(0, j - r):j + r + 1] * np.sign(jump[j])
        s = max(0, j - r) + int(np.argmax(w))                    # snap to the actual edge
        if s - cuts[-1] > fps:
            cuts.append(s)
    cuts.append(n)
    segs = [(a, b, float(e_slow[a:b].mean())) for a, b in zip(cuts[:-1], cuts[1:])]
    top = max(m for _, _, m in segs)
    drops = []
    for k, (a, b, m) in enumerate(segs):
        if k == 0 or m < max(top - 0.15, 0.6):
            continue
        if drops and a - drops[-1][1] < int(3 * fps):
            drops[-1] = (drops[-1][0], b)                        # merge across a tiny dip
        else:
            drops.append((a, b))
    return [(a, b) for a, b in drops if b - a >= int(8 * fps)]


# ------------------------------------------------------------------------------------- main

def analyze_pcm(pcm: np.ndarray, fps: int = 60, trim: bool = True, drops_at=None, find_drops: bool = True) -> Features:
    """trim: end the video 2 s after the last audible sound instead of at the end of the file.
    find_drops: False = the song has no drops at all: no ring, no flash, no build (config.toml [timing] drops).
    drops_at: the song's drops by ear (config.toml [drops]): the whole list, see _drops_from.
    In three parts: listen() (everything the drops do not change: nearly all the work, at RATE), drop_part() (the drops
    on it) and project() (both on the video's frames)."""
    return with_drops(listen(pcm, trim), drops_at, find_drops, fps=fps)


def listen(pcm: np.ndarray, trim: bool = True) -> Heard:
    """analyze_pcm but for the drops and the video's frame rate: everything that does not depend on the song's drop list
    (Heard), at RATE."""
    hop, mono = HOP, pcm.mean(1)
    n = int(np.ceil(len(mono) / hop))
    # The drum hits for the picture (the longest part), the short window's spectrum and the low-passed signal for the
    # oscilloscope need nothing of the long window's: they are worked out on threads of their own meanwhile.
    with ThreadPoolExecutor(max_workers=3) as pool:
        beat_job = pool.submit(_hits, mono)
        short_job = pool.submit(_stft, mono, 2048, hop, n)
        lp_job = pool.submit(np.convolve, mono, np.ones(96, np.float32) / 96, "same")
        return _listened(pcm, trim, hop, mono, n, short_job, beat_job, lp_job)


def _listened(pcm, trim, hop, mono, n, short_job, beat_job, lp_job) -> Heard:
    """listen()'s work, the short window's spectrum, the picture's drum hits and the low-passed signal coming from
    short_job, beat_job and lp_job."""
    fps = RATE
    # --- long window: spectrum picture and band levels ------------------------------------
    NF = 4096
    pw = _stft(mono, NF, hop, n) ** 2
    freqs = np.fft.rfftfreq(NF, 1 / SR)
    W, centers = _band_matrix(NF)
    db = 10 * np.log10(pw @ W.T + 1e-12) + 3.0 * np.log2(centers / 1000.0)   # +3 dB/oct tilt
    ref_g = np.percentile(db, 98)
    ref_k = np.maximum(np.percentile(db, 98, axis=0), ref_g - 25)   # cap per-band boost (empty bands)
    ref = 0.6 * ref_k + 0.4 * ref_g          # mostly per-band so every band dances, some true balance kept
    spec = np.clip((db - ref + 40) / 40, 0, 1) ** 1.5
    spec = _env(spec, fps, 0.0, 0.14)
    spec[:, 1:-1] = 0.2 * spec[:, :-2] + 0.6 * spec[:, 1:-1] + 0.2 * spec[:, 2:]

    def level(lo, hi, rng):
        d = 10 * np.log10(pw[:, (freqs >= lo) & (freqs < hi)].mean(1) + 1e-12)
        return np.clip((d - np.percentile(d, 98) + rng) / rng, 0, 1).astype(np.float32), d

    bass_raw, _ = level(30, 150, 24)
    mid_raw, _ = level(250, 2000, 30)
    high_raw, _ = level(4000, 16000, 30)
    level_raw, level_db = level(30, 16000, 36)

    # --- short window: onsets ------------------------------------------------------------
    NS = 2048
    ms = short_job.result()                                       # _stft(mono, NS, hop, n)
    fs = np.fft.rfftfreq(NS, 1 / SR)
    scale = np.percentile(ms, 99.9) + 1e-9
    _, _, ko = _onsets(ms, fs, 30, 150, fps, scale)
    hp, ha, ho = _onsets(ms, fs, 2000, 10000, fps, scale)
    hits = _drums(ms, fs, fps, scale)                             # for the drop finder
    beat = beat_job.result()                                      # _hits(mono): for the picture, in FINE frames

    # --- intensity, flow, structure ------------------------------------------------------
    # Loudness alone cannot tell a bass-heavy verse from a drop; how hard the drums hit can.
    perc = _gauss(ko + ho, 0.5 * fps)
    perc = np.clip(perc / (np.percentile(perc, 95) + 1e-9), 0, 1.3)
    e_raw = 0.35 * level_raw + 0.30 * bass_raw + 0.35 * perc
    e_fast, e_slow = _gauss(e_raw, 0.1 * fps), _gauss(e_raw, 1.0 * fps)
    lo, hi = np.percentile(e_slow, [10, 98])
    e_fast, e_slow = [np.clip((x - lo) / max(hi - lo, 1e-6), 0, 1) for x in (e_fast, e_slow)]

    loud = np.flatnonzero(level_db > np.percentile(level_db, 98) - 50)
    n_out = min(n, int(loud[-1] + 2.0 * fps)) if trim and len(loud) else n   # drop padded silence, keep 2 s tail

    secs = [(a, min(b, n_out)) for a, b in _find_drops(e_fast, e_slow, fps, n) if a < n_out - 4 * fps]

    s = {
        "bass": _env(bass_raw, fps, 0.010, 0.20),
        "mid": _env(mid_raw, fps, 0.020, 0.25),
        "high": _env(high_raw, fps, 0.010, 0.18),
        "level": _env(level_raw, fps, 0.020, 0.30),
        "energy": e_slow,
        # never multiply time by a reactive value (it jumps backwards); integrate a speed instead
        "flow": np.cumsum((0.4 + 1.2 * _gauss(e_fast, 0.25 * fps)) / fps).astype(np.float32),
        "loud": _loudness(pw, freqs, fps),
    }
    s = {k: np.ascontiguousarray(v[:n_out], np.float32) for k, v in s.items()}
    onsets = np.stack([hp, ha], 1).astype(np.float32).reshape(-1, 2)

    pad = 4096
    lp = lp_job.result()                                          # np.convolve(mono, np.ones(96, np.float32) / 96, "same")
    return Heard(
        n=n, n_out=n_out, spec=spec[:n_out].astype(np.float32), s=s,
        hits=np.ascontiguousarray(beat[frames_at(beat[:, 0], FINE, RATE) < n_out]), onsets=onsets[onsets[:, 0] < n_out],
        secs=secs, drums=hits, curves=_drop_curves(pw, freqs),
        _pcm=np.pad(pcm, ((pad, pad + hop), (0, 0))), _lp=np.pad(lp, (pad, pad + hop)),
        _peak=float(np.percentile(np.abs(pcm), 99.9) * 1.1 + 1e-9),
    )


def drop_part(h: Heard, drops_at=None, find_drops: bool = True, trace=None, kept=None) -> dict:
    """The song's drops on what listen() heard: {"drops": [(start, end)], "rings": [start of each main drop], "events":
    [(start, end, main)]} in seconds, to the millisecond (what the editor shows and saves), and "exact": [(start, end)]
    each moment exactly, in whole 1/EXACT s: a drop the finder found starts on its tick, one from the list at its own
    millisecond (_drops_from), and every end is a tick. project() puts each on a video's frame from "exact" (frame_at),
    so a tick halfway between two of Draft's frames goes on the later one whatever its millisecond rounds to.
    drops_at and find_drops as analyze_pcm takes them; trace and kept (the finder's drops the list keeps as found) as
    _drops_from takes them. The finder's own come with "found": each one's time, kind, how sure it is, and its start and
    end tick and the next one's start tick (what a list that keeps them saves: kept)."""
    n_out = h.n_out
    evidence = {} if drops_at is None else None                  # how sure the finder is: of its own drops only
    found = _drops_from(h.secs, h.drums, *h.curves, RATE, pins=drops_at, trace=trace, evidence=evidence, spec=h.spec,
                        kept=kept if drops_at is not None else None) if find_drops else []
    events, exact, sure = [], [], []
    for d in found:
        a, b, main = d[:3]
        if a >= n_out - 2 * RATE:                                # in the 2 s after the music: no drop (api: refused there)
            continue
        b = min(b, n_out)
        start = d[3] if len(d) > 3 else round(a / RATE, 3)
        events.append((float(start), float(round(b / RATE, 3)), bool(main)))
        exact.append((int(d[4]) if len(d) > 4 else int(a) * (EXACT // RATE), int(b) * (EXACT // RATE)))
        if evidence is not None:
            confidence, reason = evidence.get(a, (None, None))
            sure.append({"t": float(start), "main": bool(main), "confidence": confidence or "strong", "reason": reason,
                         "tick": int(a), "end": int(b)})
    part = {"drops": [(a, b) for a, b, _ in events], "rings": [a for a, _, main in events if main], "events": events,
            "exact": exact}                                      # each start and end exactly: whole 1/EXACT s (project)
    if evidence is not None:
        for x, y in zip(sure, sure[1:] + [None]):
            x["next"] = None if y is None else y["tick"]
        part["found"] = sure                                     # [{"t", "main", "confidence", "reason", "tick", "end", "next"}]
    return part


def last_start(h: Heard) -> float:
    """The latest moment a drop can start (seconds, a whole millisecond): drop_part keeps none in the last 2 s of what
    is rendered. The latest millisecond whose tick (frame_at) is still before them: what the api takes is what the
    engine draws."""
    last = h.n_out - 2 * RATE - 1
    return ((2000 * (last + 1) - 1001) // (2 * RATE)) / 1000


def with_drops(h: Heard, drops_at=None, find_drops: bool = True, part: dict | None = None, fps: int = RATE) -> Features:
    """Features at fps: what listen() heard, with the drops (drop_part(h, drops_at, find_drops), or `part` when it is at
    hand)."""
    part = drop_part(h, drops_at, find_drops) if part is None else part
    return project(h, part, fps)


def _sample(x: np.ndarray, fps: int, n: int) -> np.ndarray:
    """A curve at RATE read at the moments of a video's n frames (linear between two ticks; on a tick, the tick's)."""
    if fps == RATE:
        return x[:n]
    pos = np.minimum(np.arange(n) * (RATE / fps), len(x) - 1)
    return np.interp(pos, np.arange(len(x)), x).astype(np.float32)


def events_on(events, fps: int, n: int, exact=None) -> list:
    """Drops in seconds [(start, end, main)] on a video's frames: [(start frame, end frame, main)], each start and end
    on its nearest frame: from its exact moment (drop_part's "exact", whole 1/EXACT s, frame_at) when it is given, else
    from the seconds (frame_of). Two that land on one frame are one drop, main when either is."""
    if exact is not None:
        frames = [(frame_at(qa, EXACT, fps), frame_at(qb, EXACT, fps), bool(m)) for (qa, qb), (_, _, m) in zip(exact, events)]
    else:
        frames = [(frame_of(start, fps), frame_of(end, fps), bool(m)) for start, end, m in events]
    out = []
    for a, b, main in sorted(frames):
        if a >= n:
            continue
        b = min(max(b, a + 1), n)
        if out and out[-1][0] == a:
            out[-1] = (a, max(out[-1][1], b), out[-1][2] or bool(main))
        else:
            out.append((a, b, bool(main)))
    return out


def events_of(f) -> list:
    """f's drops on its frames: Features.events, or worked out from its drops and rings (seconds) when it has none."""
    ev = getattr(f, "events", None)
    if ev:
        return ev
    rings = getattr(f, "rings", [])
    return events_on([(a, b, any(abs(a - r) < 1e-3 for r in rings)) for a, b in getattr(f, "drops", [])], f.fps, getattr(f, "n", 1 << 40))


def _drop_scalars(events, fps: int, n: int) -> dict:
    """DROP_SCALARS on a video's frames, from the drops on them (events_on): drop (in 0.06 s, out 1.2 s), build (up to 8 s
    before a drop) and impact (1 on a drop's first frame)."""
    mask = np.zeros(n, np.float32)
    build = np.zeros(n, np.float32)
    impact = np.zeros(n, np.float32)
    prev_end = 0
    for a, b, _ in events:
        mask[a:b] = 1.0
        m = min(int(8 * fps), a - prev_end)
        if m > fps:
            build[a - m:a] = np.linspace(0, 1, m, endpoint=False) ** 2
        t = np.arange(n - a) / fps
        impact[a:] = np.maximum(impact[a:], np.exp(-t / 0.5))
        prev_end = b
    return {"drop": _env(mask, fps, 0.06, 1.2), "build": build, "impact": impact}


def project(h: Heard, part: dict, fps: int) -> Features:
    """What listen() heard and drop_part() found, on the frames of a video at fps (the module's docstring): the continuous
    curves read at each frame's moment, every event (a drum hit, an onset, a drop and its end) put on its nearest frame
    once, and the envelopes built on those frames. The spectrum stays at RATE (spec_slab reads it in seconds)."""
    assert SR % fps == 0, "fps must divide 48000 (24, 25, 30, 50, 60)"
    n = max(1, frame_at(h.n_out, RATE, fps))
    s = {k: _sample(h.s[k], fps, n) for k in CONTINUOUS}
    kf = frames_at(h.hits[:, 0], FINE, fps)
    hits = np.ascontiguousarray(h.hits[kf < n])
    ticks = np.rint(hits[:, 0]).astype(np.int64)
    kf = kf[kf < n]
    hits[:, 0] = kf
    ba = np.clip((hits[:, 1] - 0.40) / 0.50, 0.0, 1.0)
    ba = (ba * ba * (3.0 - 2.0 * ba)).astype(np.float32)          # what each is worth as a kick: gl.hit_table's ramp
    hf = frames_at(h.onsets[:, 0], RATE, fps)
    hf, ha = hf[hf < n], h.onsets[hf < n, 1]
    s.update(kick=_impulse(n, kf, ba, fps, 0.18), hit=_impulse(n, hf, ha, fps, 0.12), kick_acc=_acc(n, kf, ba, fps),
             hit_acc=_acc(n, hf, ha, fps))
    events = events_on(part["events"], fps, n, part.get("exact"))
    s.update(_drop_scalars(events, fps, n))
    return Features(fps=fps, n=n, duration=n / fps, spec=h.spec, s={k: np.ascontiguousarray(s[k], np.float32) for k in SCALARS},
                    drops=list(part["drops"]), rings=list(part["rings"]), hits=hits, _pcm=h._pcm, _lp=h._lp, _peak=h._peak,
                    events=events, beats=picture_beats(h), hit_ticks=ticks, _heard=h, _part=part)


def analyze(path: str, fps: int = 60, trim: bool = True, drops_at=None, find_drops: bool = True) -> Features:
    return analyze_pcm(decode(path), fps, trim, drops_at, find_drops)


def drop_mix(f: Features, share: float = 0.35, min_len: float = 12.0) -> np.ndarray:
    """[frames] 0..1: how much of the *drop scene* is on screen (0 = main scene).

    Showcases the opening of each drop instead of the whole of it, so the main scene keeps at
    least 1 - share of the screen time: the drop scene stays a reward, not the new normal.
    Cuts in within ~4 frames (the impact flash hides the cut), eases back out over ~2.5 s.
    On the drops' own frames (events_of), as every other drop effect.
    """
    mask = np.zeros(f.n, np.float32)
    events = events_of(f)
    if not events:
        return mask
    budget = max(min_len, share * f.duration / len(events))
    for a, b, _ in events:
        j = b if (b - a) / f.fps - budget < 6.0 else a + frame_of(budget, f.fps)   # don't leave a stub of main scene
        if j < b:                                                # leave on a strong hit, not between beats
            w = f.s["kick"][max(0, j - f.fps // 3):j + f.fps // 3]
            j = max(0, j - f.fps // 3) + int(np.argmax(w))
        mask[a:j] = 1.0
    return _env(mask, f.fps, 0.03, 0.8)


def whole_drops(f: Features) -> np.ndarray:
    """drop_mix for a drop look that was asked for, which has the whole of every drop. A main drop cuts to it under its
    flash, a soft drop fades to it, and between two drops less than 2 s apart it stays."""
    ease = lambda t: (u := np.clip(t, 0.0, 1.0)) * u * (3 - 2 * u)
    mix, i, events = np.zeros(f.n), np.arange(f.n, dtype=np.float64), events_of(f)
    for k, (a, b, main) in enumerate(events):
        if k + 1 < len(events) and (events[k + 1][0] - b) / f.fps < 2.0:
            b = max(b, events[k + 1][0])
        come = ease((i - a + 1) / f.fps / (0.05 if main else 0.5))
        mix = np.maximum(mix, np.minimum(come, 1 - ease((i - b) / f.fps / 1.2)))
    return mix.astype(np.float32)


# ------------------------------------------------------------------------------ debug / test

def debug_image(f: Features, out_png: str, title: str = "") -> None:
    """Spectrogram + curves + detected sections. The quickest way to see if analysis is sane."""
    from PIL import Image, ImageDraw
    Wd, Hs, Hc = 1600, 256, 110
    cols = np.linspace(0, f.n - 1, Wd).astype(int)
    sp = f.spec[np.linspace(0, len(f.spec) - 1, Wd).astype(int)].T[::-1]      # the spectrum is at RATE
    sp = np.repeat(sp, Hs // N_BANDS, axis=0)
    rgb = np.stack([sp ** 0.7 * 255, sp ** 1.6 * 255, 60 + sp ** 0.5 * 150], -1).astype(np.uint8)
    img = Image.new("RGB", (Wd, Hs + Hc * 3 + 20), (12, 12, 16))
    img.paste(Image.fromarray(rgb), (0, 0))
    d = ImageDraw.Draw(img, "RGBA")
    x = lambda t: int(t / f.duration * (Wd - 1))
    for a, b in f.drops:
        d.rectangle([x(a), 0, x(b), img.height], fill=(255, 40, 200, 46), outline=(255, 80, 220, 255))
    f.s["scene_mix"] = drop_mix(f)
    rows = [(("energy", (255, 255, 255)), ("build", (255, 200, 0)), ("scene_mix", (255, 60, 200))),
            (("bass", (0, 220, 255)), ("kick", (255, 120, 40))),
            (("mid", (120, 255, 120)), ("high", (255, 255, 120)), ("hit", (255, 90, 90)))]
    for r, curves in enumerate(rows):
        y0 = Hs + 10 + r * Hc
        d.line([0, y0 + Hc - 4, Wd, y0 + Hc - 4], fill=(70, 70, 80, 255))
        for name, col in curves:
            v = f.s[name][cols]
            d.line([(i, y0 + Hc - 4 - float(v[i]) * (Hc - 12)) for i in range(Wd)], fill=col + (255,))
        d.text((6, y0), "  ".join(c[0] for c in curves), fill=(230, 230, 230, 255))
    d.text((6, 4), f"{title}  {f.duration:.1f}s  drops={[(round(a, 1), round(b, 1)) for a, b in f.drops]}",
           fill=(255, 255, 255, 255))
    img.save(out_png)


def synth_song() -> np.ndarray:
    """Deterministic 56 s test song, [samples, 2] float32: a kick every 0.5 s from 1.0 s,
    quiet 0-20 s, loud 20-40 s (the "drop"), quiet 40-50 s, then 6 s of silence."""
    t = np.arange(int(56.0 * SR)) / SR
    x = np.zeros_like(t)
    for k in np.arange(1.0, 50.0, 0.5):
        m = (t >= k) & (t < k + 0.30)                    # long enough to die away: a kick that is cut off clicks, and a click is a hit
        x[m] += np.sin(2 * np.pi * 60 * (t[m] - k)) * np.exp(-(t[m] - k) / 0.04)
    x = (x + 0.3 * np.sin(2 * np.pi * 440 * t)) * np.where((t >= 20) & (t < 40), 1.0, 0.12)
    x[t >= 50] = 0.0
    return np.stack([x, x], 1).astype(np.float32)


def selftest() -> None:
    fps, kicks = 60, np.arange(1.0, 50.0, 0.5)
    f = analyze_pcm(synth_song(), fps)
    assert analyze_pcm(synth_song(), fps, trim=False).duration > 55.9, "trim=False must keep the silent tail"

    assert 51.5 < f.duration < 52.5, f"silence trim wrong: {f.duration}"
    assert len(f.drops) == 1 and abs(f.drops[0][0] - 20) < 0.3 and abs(f.drops[0][1] - 40) < 1.5, f.drops
    peaks = np.flatnonzero((f.s["kick"][1:-1] > f.s["kick"][:-2]) & (f.s["kick"][1:-1] >= f.s["kick"][2:])) + 1
    err = [np.min(np.abs(peaks / fps - k)) for k in kicks]
    assert max(err) <= 1.5 / fps, f"kick timing off by {max(err) * 1000:.0f} ms"
    assert f.s["kick_acc"][-1] > 10 and np.all(np.diff(f.s["kick_acc"]) >= 0)
    # the drum hits: one row per kick, on its frame, none twice, and the drop's kicks all equally hard
    ht = f.hits[:, 0] / fps
    assert max(np.min(np.abs(ht - k)) for k in kicks) <= 1.5 / fps, "a kick has no drum hit"
    assert len(f.hits) <= len(kicks) + 2 and np.all(np.diff(f.hits[:, 0]) >= 0.06 * fps - 1), f"{len(f.hits)} hits for {len(kicks)} kicks"
    hard = f.hits[(ht > 20.2) & (ht < 39.8), 1]
    assert hard.min() > 0.9 and hard.max() - hard.min() < 0.25, f"equal kicks must be equal hits: {hard.min():.2f}..{hard.max():.2f}"
    assert f.s["build"][int(19.8 * fps)] > 0.9 and f.s["build"][int(20.2 * fps)] == 0
    assert f.spec_slab(100).shape == (HIST, N_BANDS) and f.wave(100).shape == (WAVE_N, 2)
    assert np.all(np.diff(f.s["flow"]) > 0)
    mix = drop_mix(f)
    assert mix[int(19 * fps)] == 0 and mix[int(21 * fps)] > 0.99 and mix[-1] < 0.05

    # One timeline for every frame rate: the nearest frame, halfway on the later one, from the moment itself.
    assert [frame_of(t, 60) for t in (2.5 / 60, 50.025, 64.05, 144.867, 0.0)] == [3, 3002, 3843, 8692, 0]
    assert frame_of(8693 / 60, 30) == 4347 and frame_of(8692 / 60, 30) == 4346
    h = f._heard
    f30 = with_drops(h, part=f._part, fps=30)
    assert f30.drops == f.drops and f30.rings == f.rings and f30.n == frame_of(h.n_out / RATE, 30), (f30.drops, f.drops)
    for (a, b, main), (s, e) in zip(f30.events, f30.drops):
        assert abs(a / 30 - s) <= 0.5 / 30 + 1e-9 and abs(b / 30 - e) <= 0.5 / 30 + 1e-9 and f30.s["impact"][a] == 1.0, (a, b, s, e)
    assert np.array_equal(f30.hits[:, 0], frames_at(h.hits[:, 0], FINE, 30)[: len(f30.hits)])
    # Every event put on its frame once, from its own count in integers (docs/AUDIO_TIMING_REVIEW.md 2): a tie on the
    # later frame, either side of it on the nearer, at every rate, also far into a song and on a float32 count.
    oracle = lambda q, r, v: (2 * q * v + r) // (2 * r)                                          # noqa: E731
    assert [frame_at(*x) for x in ((3842, FINE, 60), (4991, RATE, 30), (83183, 1000, 30), (64050, 1000, 60),
                                   (64050, 1000, 30), (61733, 1000, 60))] == [961, 2496, 2495, 3843, 1922, 3704]
    for v in (24, 25, 30, 50, 60):
        for r in (FINE, RATE, 1000):
            q = np.array([0, 1, 2, 3, 5, 7, 11, 12, 13, 4991, 24002, 57601, 10 ** 9, 10 ** 9 + 1], np.int64)
            q = np.concatenate([q, (np.arange(1, 400) * r) // (2 * v)])          # moments on and either side of ties
            want = np.array([oracle(int(x), r, v) for x in q])
            assert np.array_equal(frames_at(q, r, v), want) and [frame_at(x, r, v) for x in q] == list(want), (r, v)
            small = q < 2 ** 24
            assert np.array_equal(frames_at(q[small].astype(np.float32), r, v), want[small]), (r, v)
            ties = q[(2 * q * v) % (2 * r) == r]
            assert len(ties) == 0 or np.all(frames_at(ties, r, v) * 2 * r == 2 * ties * v + r), (r, v)
    assert frame_at(h.n_out, RATE, 30) == f30.n and frames_at(h.onsets[:, 0], RATE, 30).dtype == np.int64
    assert ms_of("64.05") == 64050 and ms_of(83.183) == 83183 and ms_of(" 0.001") == 1
    assert all(np.array_equal(f30.s[k], f.s[k][::2][: f30.n]) for k in CONTINUOUS), "a 30 fps frame reads the 60 Hz curve at its moment"
    assert np.array_equal(f30.spec_slab(500), f.spec_slab(1000)), "the spectrum's history is in seconds"
    print("analyze selftest OK:", f"{len(peaks)} kicks, drop {f.drops[0]}, duration {f.duration:.2f}s")


if __name__ == "__main__":
    if len(sys.argv) > 1 and sys.argv[1] == "--selftest":
        selftest()
    elif len(sys.argv) > 1:
        import time
        t0 = time.time()
        feat = analyze(sys.argv[1])
        print(f"{feat.duration:.1f}s, {feat.n} frames, drops={feat.drops}, rings={feat.rings}, analysed in {time.time() - t0:.1f}s")
        if len(sys.argv) > 2:
            debug_image(feat, sys.argv[2], sys.argv[1].replace("\\", "/").split("/")[-1])
    else:
        print(__doc__)
