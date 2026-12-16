"""What the music does to Voltage's electricity (shaders/scenes/voltage.glsl), worked out once a song.

A discharge has a life: it strikes, holds for as long as the music feeds it, lets go and cools. A shader sees one
frame and remembers nothing, so those lives are written out here: a block of vec4s for every frame (u_discharge).
Nothing is added to the song. It all comes from its own drum hits, drops, loudness and spectrum.

Everything is worked out on the analysis' own ticks (RATE, 60 a second) and read at each video frame's moment. A
Draft and a High render show the same strikes, and a seek, a still or an export can start in the middle of one.
"""
from __future__ import annotations

from concurrent.futures import ThreadPoolExecutor

import numpy as np

from .analyze import HOP, RATE, SR, Features, _drop_scalars, _env, _stft, _workers, events_of, frames_at

ARCS = 12        # arcs that reach the cage, at most
SKY = 10         # bolts far behind, at most
NOTES = 5        # notes that hold a spark of their own
ROWS = 4 + 2 * ARCS + SKY + NOTES
NOTE_LOW, NOTE_HIGH, PER_OCTAVE = 70.0, 5200.0, 24     # where the notes are looked for, Hz, and how finely


def _ramp(x, lo, hi):
    t = np.clip((x - lo) / (hi - lo), 0, 1)
    return t * t * (3 - 2 * t)


def _level(power, span):
    """A power curve on this mix's own scale: 1 at its loud moments, 0 `span` dB under them. Silence stays black."""
    db = 10 * np.log10(power + 1e-12)
    top = max(float(np.percentile(db, 97)), -60.0)
    return np.clip(1 + (db - top) / span, 0, 1).astype(np.float32)


# ---------------------------------------------------------------------------------------------- what is heard

def _listen(pcm, n):
    """(volume, voice, syllable, starts, pan), per tick, from the stereo mix.

    volume follows how loud it is within a few hundredths of a second. voice is the sound both channels share in the
    range a voice or a lead plays in, syllable each new vowel, consonant or note of it: they move in a passage so loud
    that a level meter no longer does. starts: where one of those begins. pan: -1 left .. 1 right, for 16 bands."""
    size = 2048
    windows = np.lib.stride_tricks.sliding_window_view(pcm[4096 - size // 2:], size, axis=0)[::HOP][:n]
    win = (np.hanning(size) / size).astype(np.float32)
    bins = np.fft.rfftfreq(size, 1 / SR)
    lead = (bins >= 210) & (bins < 3200)
    group = np.clip(16 * np.log2(np.maximum(bins, 1) / NOTE_LOW) / np.log2(NOTE_HIGH / NOTE_LOW), 0, 15).astype(int)
    edges = np.searchsorted(group, np.arange(16))
    rms, mid, flux = np.zeros((3, n), np.float32)
    pan = np.zeros((n, 16), np.float32)

    def part(start):                                                       # 512 ticks, and the one before for what is new
        ix, first = slice(start, start + 512), max(start - 1, 0)
        block = windows[first:start + 512]
        left, right = np.fft.rfft(block * win, axis=2).transpose(1, 0, 2)
        block, skip = block[start - first:], start - first
        rms[ix] = np.mean(block * block, axis=(1, 2))
        l, r = (np.add.reduceat(np.abs(x[skip:]) ** 2, edges, axis=1) for x in (left, right))
        pan[ix] = (r - l) / (r + l + 1e-12)
        left, right = left[:, lead], right[:, lead]
        common = np.abs(left + right) ** 2
        power = np.maximum(common - 0.65 * np.abs(left - right) ** 2, 0.06 * common)
        mag = np.sqrt(power)
        rise = np.maximum(0, np.diff(mag, axis=0, prepend=mag[:0] if skip else np.zeros((1, mag.shape[1]), mag.dtype)))
        flux[ix] = np.sum(rise * rise, axis=1)
        mid[ix] = power[skip:].sum(1)

    with ThreadPoolExecutor(max_workers=_workers(4)) as pool:              # each part is its own numbers, in its own rows
        list(pool.map(part, range(0, n, 512)))
    volume = _env(_level(rms, 21), RATE, 0.012, 0.092)
    voice = _env(_level(mid, 22), RATE, 0.014, 0.073)
    fresh = _level(flux, 24)
    syllable = _env(_level(flux, 16) ** 2, RATE, 0, 0.067)
    # An onset: the sharpest moment within a fifteenth of a second either way, well over the third of a second round it.
    near = np.lib.stride_tricks.sliding_window_view(np.pad(fresh, 4), 9).max(1)
    usual = np.convolve(np.pad(fresh, 10, mode="edge"), np.ones(21, np.float32) / 21, "valid")
    starts = (fresh >= near) & (fresh > usual + 0.10) & (fresh > 0.15)
    return volume, voice, syllable, starts, pan


def _notes(pcm, n, pan, starts, volume):
    """[ticks, NOTES, 4]: the notes sounding now, each with a spark of its own: its place from the song's lowest notes to
    its highest (0..1), how far its spark reaches (0..1), its age in seconds, its number (+ where it is panned, 0..1).

    A note begins where something can be heard to begin (starts), at a peak that stands out of the octave round it and
    has just risen. It keeps its place while it sounds, follows a voice that glides, leaps again when it is struck
    again, and lets go when it dies away."""
    begins = np.convolve(starts, np.ones(6), "full")[2:n + 2] > 0          # from 2 ticks before an onset to 3 after
    size = 4096
    mag = _stft(pcm[4096:4096 + n * HOP].mean(1), size, HOP, n)
    hz = SR / size
    c = NOTE_LOW * 2 ** (np.arange(int(PER_OCTAVE * np.log2(NOTE_HIGH / NOTE_LOW)) + 1) / PER_OCTAVE)
    at = np.floor(c / hz).astype(int)
    w = (c / hz - at).astype(np.float32)
    db = 20 * np.log10(mag[:, at] * (1 - w) + mag[:, at + 1] * w + 1e-7)
    half = 2 ** (0.5 / PER_OCTAVE)
    for k in np.flatnonzero(c * (half * half - 1) > 1.5 * hz):           # a band of several bins: the strongest
        db[:, k] = 20 * np.log10(mag[:, int(c[k] / half / hz):int(c[k] * half / hz) + 2].max(1) + 1e-7)
    db = (db + 3.0 * np.log2(c / 1000.0)).astype(np.float32)
    level = np.clip(1 + (db - np.percentile(db, 99.5)) / 42.0, 0, 1)
    r = PER_OCTAVE // 2
    cs = np.cumsum(np.pad(db, ((0, 0), (r + 1, r)), mode="edge").astype(np.float64), 1)
    stands = db - (cs[:, 2 * r + 1:] - cs[:, :-2 * r - 1]) / (2 * r + 1)  # dB over the octave round it
    rise = db - np.concatenate([db[:4], db[:-4]])[:n]                     # dB up in a fifteenth of a second
    peak = np.zeros(db.shape, bool)
    peak[:, 1:-1] = ((db[:, 1:-1] >= db[:, :-2]) & (db[:, 1:-1] > db[:, 2:]) & (stands[:, 1:-1] > 5.5)
                     & (level[:, 1:-1] > 0.22))
    worth = level * np.clip((stands - 3) / 12, 0, 1.3) * np.where((c > 170) & (c < 1900), 1.0, 0.78)
    group = np.clip(16 * np.arange(len(c)) // len(c), 0, 15)

    out = np.zeros((n, NOTES, 4), np.float32)
    rows, cols = np.nonzero(peak)
    starts = np.searchsorted(rows, np.arange(n + 1))
    cols = cols.tolist()
    held = [None] * NOTES                            # [place, level, struck at, ticks lost, number, its peak, leap, pan]
    number, last = 0, -9
    for i in range(n):
        free = cols[starts[i]:starts[i + 1]]
        lv, wt, up = level[i], worth[i], rise[i]
        for s, t in enumerate(held):
            if t is None:
                continue
            best, score = -1, -1.0
            for q in free:
                d = abs(q - t[0])
                if d <= 2.5 and float(wt[q]) - 0.08 * d > score:
                    best, score = q, float(wt[q]) - 0.08 * d
            if best < 0:
                t[3] += 1
                t[1] *= 0.86
                if t[3] > 5:
                    held[s] = None
                continue
            free.remove(best)
            t[0] += 0.45 * (best - t[0])
            now = float(lv[best])
            if begins[i] and float(up[best]) > 7.0 and i - t[2] >= 9:     # the same note again
                number += 1
                t[2], t[4], t[5], t[6] = i, number, now, min((float(up[best]) - 4) / 14, 1.0) * now
            t[1] += 0.6 * (now - t[1])
            t[5] = max(t[5], now)
            t[7] += 0.10 * (float(pan[i, group[best]]) - t[7])
            t[3] = 0
            if t[1] < 0.60 * t[5]:
                held[s] = None
        if begins[i] and i - last >= 4 and free:
            new = sorted((q for q in free if wt[q] > 0.24 and up[q] > 5.0),
                         key=lambda q: -(float(wt[q]) * (0.5 + min(float(up[q]), 16) / 16)))[:3]
            for q in new:
                if any(t is not None and abs(t[0] - q) < 4 for t in held):
                    continue
                empty = [s for s in range(NOTES) if held[s] is None]
                if empty:
                    s = empty[number % len(empty)]
                else:                                                     # a stronger one takes the place of a tired one
                    tired = [t[1] * (0.35 + 0.65 * 0.965 ** (i - t[2])) for t in held]
                    s = int(np.argmin(tired))
                    if i - held[s][2] < 8 or float(lv[q]) < 1.2 * tired[s]:
                        continue
                number += 1
                last = i
                now = float(lv[q])
                held[s] = [float(q), now, i, 0, number, now, min((float(up[q]) - 2) / 14, 1.0) * now, float(pan[i, group[q]])]
        for s, t in enumerate(held):
            if t is None:
                continue
            age = (i - t[2]) / RATE
            reach = t[1] ** 1.5 * (0.22 + 0.26 * np.exp(-age / 0.35)) + 0.86 * t[6] * np.exp(-age / 0.085)
            out[i, s] = (t[0], reach * (0.34 + 0.86 * volume[i]), age, t[4] + 0.5 + 0.45 * t[7])
    # Its place: mostly how many of the song's notes are lower, so whatever range a song plays in goes all the way round.
    sounding = out[:, :, 1] > 0
    if sounding.any():
        x = out[:, :, 0][sounding]
        lower = np.interp(x, np.percentile(x, np.linspace(0, 100, 33)) + np.arange(33) * 1e-4, np.linspace(0, 1, 33))
        out[:, :, 0][sounding] = 0.80 * lower + 0.20 * x / (len(c) - 1)
    # One note leads at a time, the one that reaches furthest: its spark stands out from the others.
    lead = out[:, :, 1] / np.maximum(out[:, :, 1].max(1), 1e-6)[:, None]
    out[:, :, 1] = np.minimum(out[:, :, 1] * (0.66 + 0.62 * _ramp(lead, 0.70, 1.0)), 1.0)
    return out


# ------------------------------------------------------------------------------------------- what it strikes

def _arcs(wanted, strike, drop):
    """The arcs that reach the cage: ([ticks, ARCS, 4] path number, age, current, cooling 0..1; [ticks, ARCS, 4] where
    on the cage it lands, its size, seconds since it let go, unused).

    wanted: how many the music can feed. Each arc asks for more than the one before, so they come and go one by one. An
    arc holds through small dips, then lets go and cools where it is; a hard hit can feed it again before it is cold.
    On a hit one arc is the strike itself, the rest are smaller the later they come; successive strikes go to opposite
    sides and work their way round the frame."""
    n = len(wanted)
    a, b = np.zeros((n, ARCS, 4), np.float32), np.zeros((n, ARCS, 4), np.float32)
    rng = [np.random.default_rng(734 + k) for k in range(ARCS)]
    gate = [k + r.uniform(0.32, 0.83) for k, r in enumerate(rng)]
    arcs = [None] * ARCS
    beats = 0
    w_, hit_, drop_ = wanted.tolist(), strike.tolist(), drop.tolist()
    for i in range(n):
        w, hard = w_[i], hit_[i] > 0.30 or drop_[i]
        beats += hard
        new = 0
        for k in range(ARCS):
            t = arcs[k]
            if t is not None and i >= t["cold"]:
                t = arcs[k] = None
            if t is None:
                if w < gate[k]:
                    continue
                r = rng[k]
                long_ = k < 3 and (new > 0 or not hard)                    # these carry a phrase, the rest a beat
                hold, life = (r.uniform(0.10, 0.24), r.uniform(0.50, 1.30)) if long_ else (r.uniform(0.07, 0.15), r.uniform(0.20, 0.55))
                if hard:
                    power = max(hit_[i], 1.0 if drop_[i] else 0.0)
                    size = (0.70 + 0.55 * power + 0.45 * drop_[i]) * (1.0, 0.60, 0.46, 0.38, 0.33)[min(new, 4)]
                    land = 0.56 * beats + 0.381966 * new + r.uniform(-0.035, 0.035)
                else:
                    size, land = r.uniform(0.36, 0.56), r.uniform(0, 1)
                # not where another one stands already: side by side two arcs look like one drawn twice
                taken = [o["land"] for o in arcs if o is not None]
                spots = [land + d for d in (0.0, 0.11, -0.11, 0.21, -0.21, 0.32, 0.43)]
                gap = [min([abs((x - o + 0.5) % 1 - 0.5) for o in taken] + [0.5]) for x in spots]
                land = next((x for x, g in zip(spots, gap) if g > 0.085), spots[int(np.argmax(gap))]) % 1
                t = arcs[k] = dict(born=i, path=i * (ARCS + 1) + k + 1, size=size, land=land, hold=i + round(RATE * hold),
                                   stop=i + round(RATE * life), cool=round(RATE * (r.uniform(0.34, 0.62) if long_ else r.uniform(0.24, 0.46))),
                                   fed=1.0)
                t["end"] = i + round(RATE * (1.9 if long_ else 1.1))       # and then it strikes somewhere else
                t["cold"] = t["stop"] + t["cool"]
                new += 1
            elif i < t["stop"]:
                if i >= t["hold"] and w < gate[k] - 0.27:
                    t["stop"], t["cold"] = i, i + t["cool"]
            elif w >= gate[k] and hard and i < t["end"] and i - t["stop"] < 0.45 * t["cool"]:
                t["stop"] = i + round(RATE * rng[k].uniform(0.12, 0.34))
                t["hold"], t["cold"] = i + round(RATE * 0.075), t["stop"] + t["cool"]
            if i < t["stop"]:
                t["fed"] += 0.5 * (min(max(w - gate[k] + 0.65, 0.0), 1.0) - t["fed"])
            a[i, k] = (t["path"], (i - t["born"]) / RATE, (0.46 + 0.54 * t["fed"]) * (0.55 + 0.45 * min(t["size"], 1.6)),
                       max(0, i - t["stop"]) / t["cool"])
            b[i, k] = (t["land"], t["size"], max(0, i - t["stop"]) / RATE, 0)
    load = (a[:, :, 2] * (1 - a[:, :, 3])).sum(1)                          # one supply feeds them all
    a[:, :, 2] /= np.sqrt(1 + 0.42 * np.maximum(0, load - 2.1))[:, None]
    return a, b


def _sky(volume, kicks, snap, syllable, drop):
    """[ticks, SKY, 4]: the storm far behind: each bolt's number, age, strength, and how far it is spent (0..1).

    How many a hit lights, how bright they are and how long they last all go with the volume it lands in: one faint
    bolt for a soft kick in a quiet passage, half the sky for a hard one at full volume, every step between.
    The owner, 2026-12-16: "tune down the background bolts to be 20% less bright and fire 20% less often": every fifth
    hit that would light the sky (a drop's never) lights nothing, and every bolt is 0.8 as strong."""
    n = len(volume)
    out = np.zeros((n, SKY, 4), np.float32)
    until, strong = np.zeros(SKY, int), np.zeros(SKY)
    prev, count = -RATE, 0
    for i in np.flatnonzero((kicks > 0.025) | (snap > 0.30) | drop):
        v = float(volume[i])
        drum = max(float(kicks[i]), float(drop[i]))
        accent = max(drum, float(snap[i]) * (0.48 + 0.30 * float(syllable[i])))
        if drum == 0 and (i - prev < 0.16 * RATE or accent * v < 0.14):
            continue
        prev = i
        count += 1
        if count % 5 == 0 and not drop[i]:
            continue
        bolts = 1 + int(4.8 * v ** 1.5 * drum + 0.25) + 2 * int(drop[i]) if drum > 0 else 1 + int(1.5 * v * accent)
        power = 0.8 * (0.20 + 0.80 * v ** 1.2) * (0.35 + 0.65 * accent)
        for j in range(bolts):
            weight = power / (1 + 0.36 * j)
            # A new bolt takes a spent one's place, or the weakest one's if it outshines it.
            left = np.where(until > i, strong * (until - i), 0)
            s = int(np.argmin(left))
            if until[s] > i and not drop[i] and weight * RATE * 0.3 < left[s]:
                break
            life = max(2, round((0.22 + 0.42 * v - 0.025 * j) * RATE))
            end = min(n, i + life)
            out[i:max(end, until[s]), s] = 0
            until[s], strong[s] = end, weight
            age = np.arange(end - i)
            out[i:end, s] = np.stack([np.full(end - i, i * (SKY + 1) + j + 1), age / RATE, np.full(end - i, weight), age / life], 1)
    return out


def _last(events, n, volume):
    """[ticks, 4]: the newest of these events: its number, how long ago, how hard, the volume it landed in."""
    at = np.arange(n)
    last = np.maximum.accumulate(np.where(events > 0, at, 0))
    return np.stack([last, (at - last) / RATE, events[last], volume[last]], 1).astype(np.float32)


def timeline(f: Features, weights: np.ndarray) -> np.ndarray:
    """[frames, ROWS, 4] float32: u_discharge for every frame. weights: the kick on each frame, 0..1 (badge.motion).

    0      volume, voice, syllable                2      the last kick: number, age, weight, volume then
    1      thump, snap, pull                      3      the last snare or stab, the same
    4..    the arcs, then the arcs again (_arcs); the sky (_sky); the notes (_notes)"""
    frames = frames_at(np.arange(f.n), f.fps, RATE)                        # each video frame's own tick
    n = int(frames[-1]) + 1
    heard = getattr(f, "_heard", None)

    def curve(k):
        x = heard.s[k] if heard is not None and k in heard.s else np.interp(np.arange(n), frames, f.s[k])
        return np.asarray(x, np.float32)[np.minimum(np.arange(n), len(x) - 1)]

    def ticks(x):                                                          # events on the frames, put on their ticks
        out = np.zeros(n, np.float32)
        np.maximum.at(out, frames[:len(x)], np.asarray(x, np.float32))
        return out

    events = [(int(frames[min(a, f.n - 1)]), int(frames[min(b, f.n - 1)]) + (b >= f.n), main) for a, b, main in events_of(f)]
    energy, bass, build = curve("energy"), curve("bass"), _drop_scalars(events, RATE, n)["build"]
    quick, voice, syllable, starts, pan = _listen(f._pcm, n)
    # Short peaks, loudness against the song's average, then the phrase's own energy.
    volume = 0.50 * quick + 0.29 * _ramp(curve("loud"), 0.33, 1.39) + 0.21 * energy
    drop, section = np.zeros(n, bool), np.zeros(n, np.float32)
    for a, b, main in events:
        drop[a] = True
        section[a:b] = 1.0 if main else 0.70
    kicks = ticks(np.clip(weights, 0, 1))
    # A snare, a clap or a stab makes branches and lights the cage. It never gets the bass drum's stroke.
    snap = np.zeros(f.n, np.float32)
    hits = getattr(f, "hits", None)
    if hits is not None and len(hits):
        np.maximum.at(snap, hits[:, 0].astype(int), _ramp(hits[:, 1], 0.45, 1.35) * (0.42 + 0.58 * hits[:, 2]))
    snap = ticks(snap) * (1 - kicks)
    thump, crack = _env(kicks, RATE, 0, 0.088), _env(snap, RATE, 0, 0.061)
    # The charge draws in just before a hard hit, and lets the last one's light be seen through a roll.
    lead = round(RATE * 0.085)
    pull = np.zeros(n, np.float32)
    for i in np.flatnonzero((kicks > 0.42) | drop):
        start = max(0, i - lead)
        pull[start:i] = np.maximum(pull[start:i], max(kicks[i], float(drop[i])) * (np.arange(1, i - start + 1) / lead) ** 2)
    pull *= 1 - thump

    field = 0.55 * energy + 0.27 * volume + 0.18 * bass
    steady = np.maximum(0, 6.8 * (field - 0.50)) + section * (0.38 + 0.82 * volume)
    thrust = thump * (1.9 + 3.6 * volume) + 1.27 * crack + 0.82 * syllable
    wanted = (steady + thrust * _ramp(field + 0.16 * section, 0.29, 0.88)) * (1 - 0.65 * build ** 3)
    # A drop's first frame gets its strike whatever the music does under it, and rings down on its own.
    wanted = np.maximum(wanted, _env(drop.astype(np.float32), RATE, 0, 0.092) * (6.8 + 4.7 * field))

    out = np.zeros((n, ROWS, 4), np.float32)
    out[:, 0, :3] = np.stack([volume, voice, syllable], 1)
    out[:, 1, :3] = np.stack([thump, crack, pull], 1)
    out[:, 2] = _last(np.where(kicks > 0.025, kicks, 0), n, volume)
    out[:, 3] = _last(np.where(snap > 0.28, snap, 0), n, volume)
    out[:, 4:4 + ARCS], out[:, 4 + ARCS:4 + 2 * ARCS] = _arcs(wanted, kicks, drop)
    out[:, 4 + 2 * ARCS:4 + 2 * ARCS + SKY] = _sky(volume, kicks, snap, syllable, drop)
    out[:, 4 + 2 * ARCS + SKY:] = _notes(f._pcm, n, pan, starts, volume)
    return np.ascontiguousarray(out[frames])
