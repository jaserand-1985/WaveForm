r"""How well the drop finder does on its own, what each video's frames make of it, and whether a list by ear is honoured
to the frame (docs/AUDIO_TIMING_PLAN.md; corrected by docs/AUDIO_TIMING_REVIEW.md 1).

    python tools\drop_score.py                                    # the songs folder in the settings, config.toml's lists
    python tools\drop_score.py --songs "D:\A" --songs "D:\B"      # songs from several folders
    python tools\drop_score.py --settings "...\WaveForm\user.json" --labels labels.json --out after.json --compare before.json
    python tools\drop_score.py --only "Song,Song" --fps 60 --trace # only these, one rate, each candidate the finder weighed

Reference marks: config.toml [drops], overlaid by title with the drop lists of a settings file (an installed app's
user.json; an empty list there is "no drops"). Both are scored: "config" (config.toml's lists alone) and "combined".
--labels freezes them: the first run writes them there, later runs read them from there, so a before and an after are
scored against the same marks whatever the settings say meanwhile.

Three reports, the same matching for all (one to one, the nearest pairs first, within TOL = 0.1 s inclusive; only then
is main/soft compared):
  source  the finder's own drops (every song analysed with no list: the labels never reach it), at the times it found
          them: its ticks at analyze.RATE, before anything is rounded. Once: it is the same for every video.
  output  per rate: what a video at that rate draws, read from its frames: [(start / fps, main)] of Features.events, and
          the rings from gl.hit_table's ring rows on their own (a ring row is the ring; a main event is not). The
          projection is checked against an oracle of its own (frame_oracle, integers only): every source start and end
          on the frame it converts to. A frame grid can move a drop out of the tolerance (Draft's 30 fps puts a tick
          halfway between two frames on the later one): such a drop is named as an output-only miss.
  approval per rate: the finder's drops kept as the editor keeps them (They're right, Use what the finder found: the
          list and the snapshot of their ticks, editor_entries), through the engine's drop cache (written, read back):
          the drops' frames, the drop, impact and build curves, the ring rows and the scene mix must be what the finder's
          own analysis draws (docs/AUDIO_TIMING_REVIEW.md 3). Also named: what the same list with no snapshot (a list
          by ear at those times) would change.
  pinned  per rate: every song analysed with its combined list. Each mark's frame is worked out here from its
          milliseconds (frame_oracle), two on one frame merged once (main wins), and compared with Features.events,
          with the ring rows (exactly one on each main drop's frame, none elsewhere) and with the impact (1 on each
          start frame). Missing, duplicate, unexpected, wrong-kind and rejected (outside what the engine takes) are
          counted apart; every mark counts, so a mark that goes missing can never make the report cleaner.

Held-out: songs are split by a hash of their title with its brackets taken off (so "Unseen" and "Unseen (Halloween
Edition)" go together); a quarter of the groups are held out. Tune on the rest, report both.

A run with no song found fails (exit code 1). Missing and ambiguous titles are named.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import re
import sys
import time
from collections import Counter
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT))
from stviz import analyze as A  # noqa: E402
from stviz import config  # noqa: E402
from stviz import preview as P  # noqa: E402

AUDIO = (".mp4", ".m4a", ".flac", ".mp3", ".wav")
TOL = 0.1


def frame_oracle(q: int, rate: int, fps: int) -> int:
    """The frame (at fps) of a moment q / rate seconds from the start (q a whole number: a tick of `rate`): the nearest
    frame, and a moment halfway between two on the later one. Integers only, independent of the engine's own
    conversions (docs/AUDIO_TIMING_REVIEW.md 2)."""
    return (2 * int(q) * fps + rate) // (2 * rate)


def ms_of(t: float) -> int:
    """A time as the settings hold it (at most three decimals) in whole milliseconds."""
    return int(round(float(t) * 1000))


def parse_marks(lst) -> list[tuple[float, bool]]:
    """A list as the settings hold it (73.4 main, "113.0 soft") -> [(seconds, main)]."""
    return sorted((float(str(x).lower().replace("soft", "").strip()), "soft" not in str(x).lower()) for x in lst)


def labels_from(settings: Path | None) -> dict:
    """{"config": {title: [entries]}, "combined": {...}}: config.toml's lists, and those overlaid by the settings file's."""
    base = config.load(user=False).get("drops", {})
    combined = dict(base)
    if settings is not None:
        combined.update(json.loads(settings.read_text(encoding="utf-8")).get("drops") or {})
    return {"config": {k: list(v) for k, v in base.items()}, "combined": {k: list(v) for k, v in combined.items()}}


def heldout(title: str) -> bool:
    group = re.sub(r"\s*\(.*?\)", "", title).strip().lower()
    return int(hashlib.sha1(group.encode("utf-8")).hexdigest()[:8], 16) % 4 == 0


def match(preds, marks, tol=TOL) -> list[tuple[int, int]]:
    """One to one, nearest pairs first, within tol seconds (inclusive): [(prediction index, mark index)]."""
    pairs = sorted((abs(p[0] - m[0]), i, j) for i, p in enumerate(preds) for j, m in enumerate(marks) if abs(p[0] - m[0]) <= tol + 1e-9)
    used_p, used_m, out = set(), set(), []
    for _, i, j in pairs:
        if i not in used_p and j not in used_m:
            used_p.add(i)
            used_m.add(j)
            out.append((i, j))
    return out


def score(preds, marks) -> dict:
    """The counts of one song (or of several, added up by total())."""
    pairs = match(preds, marks)
    pm = {i: j for i, j in pairs}
    mp = {j: i for i, j in pairs}
    s = dict(main_marks=sum(m for _, m in marks), soft_marks=sum(not m for _, m in marks),
             main_preds=sum(p for _, p in preds), soft_preds=sum(not p for _, p in preds),
             main_found=0, main_ring=0, soft_ok=0, main_extra=0, soft_extra=0, main_as_soft=0, soft_as_main=0,
             missed=0, false_pos=0, errors=[], notes=[])
    for j, (t, main) in enumerate(marks):
        if j not in mp:
            s["missed"] += 1
            s["notes"].append(f"missed {'main' if main else 'soft'} {t:.2f}")
            continue
        pt, pmain = preds[mp[j]]
        s["errors"].append(round(pt - t, 4))
        if main:
            s["main_found"] += 1
            s["main_ring"] += pmain
            if not pmain:
                s["main_as_soft"] += 1
                s["notes"].append(f"{t:.2f} main found soft")
        else:
            s["soft_ok"] += not pmain
            if pmain:
                s["soft_as_main"] += 1
                s["notes"].append(f"ring on the soft drop {t:.2f}")
    for i, (t, main) in enumerate(preds):
        hit_main = i in pm and marks[pm[i]][1]
        if main and not hit_main:
            s["main_extra"] += 1
        if not main and not (i in pm and not marks[pm[i]][1]):
            s["soft_extra"] += 1
        if i not in pm:
            s["false_pos"] += 1
            s["notes"].append(f"{'ring' if main else 'soft'} at {t:.2f}, not in the list")
    return s


def ring_score(ring_times, marks) -> dict:
    """The rings on their own (gl.hit_table's ring rows, seconds) against the main marks: how many main marks have a
    ring (one to one, TOL), and how many rings no main mark."""
    mains = [(t, True) for t, m in marks if m]
    pairs = match([(t, True) for t in ring_times], mains)
    return {"right": len(pairs), "of": len(mains), "extra": len(ring_times) - len(pairs)}


def flagged(found: list[dict], marks) -> list[tuple[str, bool, str]]:
    """Each automatic drop's (confidence, right, reason): right = matched to a mark of its own kind (one to one, 0.1 s)."""
    preds = [(f["t"], f["main"]) for f in found]
    pm = dict(match(preds, marks))
    return [(f["confidence"], i in pm and marks[pm[i]][1] == f["main"], f.get("reason") or "") for i, f in enumerate(found)]


def total(rows: list[dict]) -> dict:
    out = {k: sum(r[k] for r in rows) for k in rows[0] if k not in ("errors", "notes")} if rows else {}
    out["errors"] = [e for r in rows for e in r["errors"]]
    return out


def table(t: dict) -> str:
    e = np.array(t["errors"]) * 1000 if t["errors"] else np.zeros(1)
    return (f"main found {t['main_found']}/{t['main_marks']}, with ring {t['main_ring']}/{t['main_marks']}, "
            f"main without a main mark {t['main_extra']}; soft right {t['soft_ok']}/{t['soft_marks']} "
            f"(of {t['soft_preds']} soft predicted); swaps main->soft {t['main_as_soft']}, soft->main {t['soft_as_main']}; "
            f"missed {t['missed']}, false {t['false_pos']}; error mean {e.mean():+.0f} ms, median {np.median(e):+.0f}, "
            f"worst {np.abs(e).max():.0f}")


def ring_frames(f) -> list[int]:
    """The frames the engine starts a ring on: gl.hit_table's ring rows, each row once (a duplicate is two)."""
    from stviz import gl
    tab = gl.hit_table(f)
    return [int(round(float(r[0]))) for r in tab if r[2] > 0]


def source_drops(h, trace=None) -> list[tuple]:
    """The finder's own drops as it found them, before anything is rounded: [(start tick, end tick, main, confidence,
    reason)] at analyze.RATE, the ones drop_part keeps (none in the 2 s after the music; ends cut at it)."""
    ev = {}
    raw = A._drops_from(h.secs, h.drums, *h.curves, A.RATE, evidence=ev, spec=h.spec, **({"trace": trace} if trace is not None else {}))
    out = []
    for d in raw:
        a, b, main = int(d[0]), int(d[1]), bool(d[2])
        if a >= h.n_out - 2 * A.RATE:
            continue
        conf, why = ev.get(a, (None, None))
        out.append((a, min(b, h.n_out), main, conf or "strong", why))
    return out


def video_frames(h, fps: int) -> int:
    """The frames a video at fps has (the oracle on the analysis' own length)."""
    return max(1, frame_oracle(h.n_out, A.RATE, fps))


def expected_auto(src, fps: int, n: int) -> list[tuple[int, int, bool, list[int]]]:
    """The finder's drops on a video's frames by the oracle: [(start, end, main, the source drops on it)], two on one
    frame merged once (main wins, the later end)."""
    out = []
    for i, (a, b, main, _, _) in enumerate(sorted(src)):
        fa = frame_oracle(a, A.RATE, fps)
        if fa >= n:
            continue
        fb = min(max(frame_oracle(b, A.RATE, fps), fa + 1), n)
        if out and out[-1][0] == fa:
            pa, pb, pm, ids = out[-1]
            out[-1] = (fa, max(pb, fb), pm or main, ids + [i])
        else:
            out.append((fa, fb, main, [i]))
    return out


def output_report(src, events, rings, impact, fps: int, n: int, marks) -> dict:
    """One video's drops against the marks (score), its rings on their own (ring_score), and its projection against the
    oracle: each source start and end on its frame, one ring row on each main drop's frame and none elsewhere, the
    impact 1 on each start. events: Features.events; rings: ring_frames; impact: Features.s["impact"]."""
    preds = [(a / fps, bool(main)) for a, _, main in events]
    want = expected_auto(src, fps, n)
    got = {a: (b, m) for a, b, m in events}
    starts = Counter(a for a, _, _ in events)
    rc = Counter(rings)
    mains = {a for a, _, m in events if m}
    srt = sorted(src)
    found = []                                                   # each output drop's confidence, through the same mapping
    for a, _, main in events:
        ids = next((w[3] for w in want if w[0] == a), [])
        mine = [srt[i] for i in ids if srt[i][2] == main] or [srt[i] for i in ids]
        check = [s for s in mine if s[3] == "check"]
        found.append({"t": a / fps, "main": bool(main), "confidence": "check" if check else "strong",
                      "reason": check[0][4] if check else None})
    proj = {"start_off": [round(w[0] / fps, 3) for w in want if w[0] not in got],
            "end_off": [round(w[0] / fps, 3) for w in want if w[0] in got and got[w[0]][0] != w[1]],
            "kind_off": [round(w[0] / fps, 3) for w in want if w[0] in got and got[w[0]][1] != w[2]],
            "unexpected": [round(a / fps, 3) for a in starts if a not in {w[0] for w in want}],
            "duplicate": [round(a / fps, 3) for a, c in starts.items() if c > 1],
            "ring_missing": [round(a / fps, 3) for a in mains if rc[a] == 0],
            "ring_duplicate": [round(a / fps, 3) for a, c in rc.items() if c > 1],
            "ring_unexpected": [round(a / fps, 3) for a in rc if a not in mains],
            "impact_off": [round(a / fps, 3) for a in starts if a < len(impact) and abs(float(impact[a]) - 1.0) > 1e-6]}
    return {"preds": preds, "found": found, "rings": ring_score([a / fps for a in rings], marks), "projection": proj}


def pinned_report(marks, events, rings, impact, fps: int, lo: int, hi: int) -> dict:
    """A list by ear on a video's frames. marks: [(seconds, main)]; events: Features.events of the analysis with that
    list; rings: ring_frames; impact: Features.s["impact"]; lo, hi: the ticks (analyze.RATE) a drop may start on (a mark
    outside them is refused: "rejected", still counted). Each mark's frame from its milliseconds (frame_oracle), two on
    one frame merged once, main winning."""
    exp, rejected = {}, []
    for t, main in marks:
        ms = ms_of(t)
        if ms <= 0 or not lo <= frame_oracle(ms, 1000, A.RATE) <= hi:
            rejected.append(round(t, 3))
            continue
        fr = frame_oracle(ms, 1000, fps)
        exp[fr] = exp.get(fr, False) or main
    starts = Counter(a for a, _, _ in events)
    kinds = {a: m for a, _, m in events}
    rc = Counter(rings)
    sec = lambda a: round(a / fps, 3)  # noqa: E731
    out = {"marks": len(marks), "expected": len(exp), "rejected": rejected,
           "missing": [sec(a) for a in exp if a not in starts],
           "duplicate": [sec(a) for a, c in starts.items() if c > 1],
           "unexpected": [sec(a) for a in starts if a not in exp],
           "kind": [sec(a) for a in exp if a in kinds and kinds[a] != exp[a]],
           "ring_missing": [sec(a) for a, m in exp.items() if m and rc[a] == 0],
           "ring_duplicate": [sec(a) for a, c in rc.items() if c > 1],
           "ring_unexpected": [sec(a) for a in rc if not exp.get(a)],
           "impact_off": [sec(a) for a in exp if a < len(impact) and abs(float(impact[a]) - 1.0) > 1e-6],
           "ends": [[sec(a), sec(b)] for a, b, _ in events]}
    out["clean"] = not any(out[k] for k in ("rejected", "missing", "duplicate", "unexpected", "kind", "ring_missing",
                                            "ring_duplicate", "ring_unexpected", "impact_off"))
    return out


def editor_entries(found: list[dict]) -> tuple[list, dict]:
    """What the editor saves when it keeps the finder's drops: the list as the settings write it (a main drop's seconds,
    a soft one's "61.735 soft", to the millisecond: ui drops.rs Mark::entry, api._drop_entry) and the snapshot of their
    ticks as the engine reads it back ({millisecond: (tick, end, next)}: preview.kept_drops)."""
    entries, kept = [], {}
    for f in found:
        q = ms_of(f["t"])
        s = f"{q / 1000:.3f}"
        entries.append(q / 1000 if f["main"] else f"{s[:-1] if s.endswith('0') else s} soft")
        kept[q] = (f["tick"], f["end"], f["next"])
    return entries, kept


def approval_report(path, h, auto: dict, fps: int, trim: bool) -> dict:
    """The finder's drops kept as the editor keeps them, against the finder's own analysis at fps (see the module's
    docstring): {"same", "diffs": what differs, "without": [(start, end as found, end with no snapshot)] seconds}."""
    from stviz import gl
    entries, kept = editor_entries(auto["found"])
    fa = A.with_drops(h, part=auto, fps=fps)
    P.analysis(str(path), fps, entries, True, trim, kept)               # written to the cache ...
    fb = P.analysis(str(path), fps, entries, True, trim, kept)          # ... and read back
    diffs = [] if fa.events == fb.events else ["frames"]
    diffs += [k for k in ("drop", "impact", "build") if not np.array_equal(fa.s[k], fb.s[k])]
    rows = lambda f: gl.hit_table(f)[:, :3].tolist()  # noqa: E731
    diffs += [] if rows(fa) == rows(fb) else ["rings and kicks"]
    diffs += [] if np.array_equal(A.drop_mix(fa), A.drop_mix(fb)) else ["scene mix"]
    plain = A.with_drops(h, part=A.drop_part(h, entries, True), fps=fps)
    without = [(round(a / fps, 3), round(b / fps, 3), round(b2 / fps, 3)) for (a, b, _), (a2, b2, _) in zip(fa.events, plain.events) if (a, b) != (a2, b2)]
    return {"same": not diffs, "diffs": diffs, "without": without}


def _problems(r: dict, keys) -> list[str]:
    return [f"{k} {', '.join(f'{x:.3f}' for x in r[k])}" for k in keys if r[k]]


PROJ_KEYS = ("start_off", "end_off", "kind_off", "unexpected", "duplicate", "ring_missing", "ring_duplicate", "ring_unexpected", "impact_off")
PIN_KEYS = ("rejected", "missing", "duplicate", "unexpected", "kind", "ring_missing", "ring_duplicate", "ring_unexpected", "impact_off")


def find_files(folders: list[Path], titles) -> tuple[dict, list, list]:
    """{title: file}, missing titles, ambiguous titles (more than one file of that name)."""
    files = [p for d in folders if d.is_dir() for p in sorted(d.iterdir()) if p.suffix.lower() in AUDIO]
    found, missing, ambiguous = {}, [], []
    for title in sorted(titles):
        hits = [p for p in files if p.stem.lower() == title.lower()]
        if not hits:
            missing.append(title)
        elif len(hits) > 1:
            ambiguous.append(title)
        else:
            found[title] = hits[0]
    return found, missing, ambiguous


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--songs", action="append", help="a folder of songs (more than one allowed); default: the settings' songs folder")
    ap.add_argument("--settings", help="a user.json whose drop lists overlay config.toml's (by title)")
    ap.add_argument("--labels", help="frozen reference marks: written on the first run, read on later ones")
    ap.add_argument("--fps", default="60,30", help="output rates to score, e.g. 60,30")
    ap.add_argument("--only", help="only these titles, comma-separated")
    ap.add_argument("--out", help="write every number to this JSON file")
    ap.add_argument("--compare", help="a JSON file of an earlier run: name the songs whose results changed")
    ap.add_argument("--no-pinned", action="store_true", help="skip the pinned checks")
    ap.add_argument("--trace", action="store_true", help="print what the finder weighed near each mark and drop")
    ap.add_argument("--fresh", action="store_true", help="listen to every song again (not the analysis kept in .cache)")
    a = ap.parse_args()

    cfg = config.load(user=False)
    folders = [Path(p) for p in (a.songs or [cfg["songs_dir"]])]
    if a.labels and Path(a.labels).is_file():
        labels = json.loads(Path(a.labels).read_text(encoding="utf-8"))
    else:
        labels = labels_from(Path(a.settings) if a.settings else None)
        if a.labels:
            Path(a.labels).write_text(json.dumps(labels, indent=1, ensure_ascii=False), encoding="utf-8")
    titles = set(labels["combined"])
    if a.only:
        want = {s.strip().lower() for s in a.only.split(",")}
        titles = {t for t in titles if t.lower() in want}
    found, missing, ambiguous = find_files(folders, titles)
    print(f"{len(found)} songs found; missing {len(missing)}: {', '.join(missing) or '-'}; ambiguous {len(ambiguous)}: {', '.join(ambiguous) or '-'}")
    if not found:
        print("no song matched: nothing scored", file=sys.stderr)
        return 1
    rates = [int(x) for x in a.fps.split(",") if x.strip()]
    trim = bool(cfg["timing"]["trim_silence"])
    marks = {kind: {t: parse_marks(v) for t, v in labels[kind].items()} for kind in ("config", "combined")}
    result = {"labels": labels, "missing": missing, "ambiguous": ambiguous, "songs": {}, "seconds": {}, "rates": rates}
    for title, path in found.items():
        t0 = time.time()
        # one listening for every rate and list: the engine's own, kept in .cache (stviz.preview.heard) unless --fresh
        h = A.listen(A.decode(str(path)), trim) if a.fresh else P.heard(str(path), trim)
        row = result["songs"][title] = {"heldout": heldout(title)}
        trace = [] if a.trace else None
        src = source_drops(h, trace)
        preds = [(s / A.RATE, main) for s, _, main, _, _ in src]
        row["source"] = {"preds": preds, "found": [{"t": s / A.RATE, "main": main, "confidence": c, "reason": w} for s, _, main, c, w in src],
                         **{k: score(preds, marks[k].get(title, [])) for k in ("config", "combined")}}
        auto = A.drop_part(h, None, True)
        pinned = None if a.no_pinned else A.drop_part(h, labels["combined"][title], True)
        for fps in rates:
            f = A.with_drops(h, part=auto, fps=fps)
            o = output_report(src, f.events, ring_frames(f), f.s["impact"], fps, video_frames(h, fps), marks["combined"].get(title, []))
            o.update({k: score(o["preds"], marks[k].get(title, [])) for k in ("config", "combined")})
            row[str(fps)] = o
            if auto.get("found") and "next" in auto["found"][0]:          # an engine that keeps the finder's ticks
                o["approval"] = approval_report(path, h, auto, fps, trim)
            if pinned is not None:
                g = A.with_drops(h, part=pinned, fps=fps)
                o["pinned"] = pinned_report(marks["combined"][title], g.events, ring_frames(g), g.s["impact"], fps, 0, h.n_out - 2 * A.RATE - 1)
        result["seconds"][title] = round(time.time() - t0, 2)
        parts = ["source: " + ("; ".join(row["source"]["combined"]["notes"]) or "ok")]
        for fps in rates:
            o = row[str(fps)]
            only = sorted(set(o["combined"]["notes"]) - set(row["source"]["combined"]["notes"]))
            proj = _problems(o["projection"], PROJ_KEYS)
            parts.append(f"{fps}: " + "; ".join((["frames: " + "; ".join(only)] if only else []) + (["projection: " + "; ".join(proj)] if proj else [])) if only or proj else f"{fps}: same")
            if pinned is not None and not o["pinned"]["clean"]:
                parts.append(f"{fps} pinned: " + "; ".join(_problems(o["pinned"], PIN_KEYS)))
            if "approval" in o and not o["approval"]["same"]:
                parts.append(f"{fps} approval changes: " + ", ".join(o["approval"]["diffs"]))
        clean = all(p.endswith(("ok", "same")) for p in parts)
        print(f"{'  ' if clean else '!!'} {title:28s} {' | '.join(parts)}", flush=True)
        if a.trace:                                              # rates share one analysis: the trace once
            near = [t for t, _ in marks["combined"].get(title, [])] + [t for t, _ in preds]
            for c in trace:
                if c["what"] != "candidate" or any(abs(c["t"] - x) <= 1.5 for x in near):
                    print("      " + "  ".join(f"{k}={v}" for k, v in c.items() if v is not None))

    print()
    songs = result["songs"]
    splits = (("all", lambda r: True), ("tuning", lambda r: not r["heldout"]), ("held-out", lambda r: r["heldout"]))
    for kind in ("config", "combined"):
        for part, keep in splits:
            rows = [r["source"][kind] for r in songs.values() if keep(r)]
            if rows:
                print(f"source  {kind:8s} {part:8s} {len(rows):2d} songs: {table(total(rows))}")
    for part, keep in splits[1:]:
        fl = [x for t, r in songs.items() if keep(r) for x in flagged(r["source"]["found"], marks["combined"].get(t, []))]
        for c in ("strong", "check"):
            got = [x for x in fl if x[0] == c]
            print(f"source  {part:8s} {c:6s}: {sum(not ok for _, ok, _ in got)} of {len(got)} wrong"
                  + (f"  ({', '.join(sorted({w for _, _, w in got}))})" if c == "check" and got else ""))
    print()
    for fps in rates:
        for kind in ("config", "combined"):
            rows = [r[str(fps)][kind] for r in songs.values()]
            print(f"{fps:2d} fps   {kind:8s} all      {len(rows):2d} songs: {table(total(rows))}")
        rs = [r[str(fps)]["rings"] for r in songs.values()]
        print(f"{fps:2d} fps   rings, from the ring rows: {sum(x['right'] for x in rs)}/{sum(x['of'] for x in rs)} main marks with a ring, "
              f"{sum(x['extra'] for x in rs)} rings without a main mark")
        pr = {k: sum(len(r[str(fps)]["projection"][k]) for r in songs.values()) for k in PROJ_KEYS}
        print(f"{fps:2d} fps   projection (oracle): " + ", ".join(f"{v} {k.replace('_', ' ')}" for k, v in pr.items()))
        lost = [f"{t} {n.split()[-1]}" for t, r in songs.items() for n in sorted(set(r[str(fps)]["combined"]["notes"]) - set(r["source"]["combined"]["notes"]))
                if n.startswith("missed")]
        print(f"{fps:2d} fps   output-only misses (the frame grid, not the finder): {', '.join(lost) or 'none'}")
        fl = [x for t, r in songs.items() for x in flagged(r[str(fps)]["found"], marks["combined"].get(t, []))]
        print(f"{fps:2d} fps   confidence: " + "; ".join(f"{c} {sum(not ok for x, ok, _ in fl if x == c)} of {sum(x == c for x, _, _ in fl)} wrong" for c in ("strong", "check")))
        ap = [(t, r[str(fps)]["approval"]) for t, r in songs.items() if "approval" in r[str(fps)]]
        if ap:
            wo = [(t, x) for t, r in ap for x in r["without"] if abs(x[1] - x[2]) > 0.5]
            print(f"{fps:2d} fps   approval: {sum(r['same'] for _, r in ap)} of {len(ap)} songs draw the finder's drops kept as found exactly as "
                  f"found; with no snapshot {sum(len(r['without']) for _, r in ap)} drops would change, {len(wo)} ends by over 0.5 s"
                  + (": " + ", ".join(f"{t} {x[1]:.3f} -> {x[2]:.3f}" for t, x in wo) if wo else ""))
        if not a.no_pinned:
            p = [r[str(fps)]["pinned"] for r in songs.values()]
            print(f"{fps:2d} fps   pinned: {sum(x['marks'] for x in p)} marks ({sum(x['expected'] for x in p)} frames after merging): "
                  + ", ".join(f"{sum(len(x[k]) for x in p)} {k.replace('_', ' ')}" for k in PIN_KEYS)
                  + f"; {sum(x['clean'] for x in p)} of {len(p)} songs clean")
        print()
    if a.compare and Path(a.compare).is_file():
        old = json.loads(Path(a.compare).read_text(encoding="utf-8"))
        print("Changed since", a.compare)
        for title, row in songs.items():
            before = old.get("songs", {}).get(title)
            if before is None:
                continue
            for key in ["source"] + [str(fps) for fps in rates]:
                if key not in before or "combined" not in before[key]:
                    continue
                o, n = before[key]["combined"]["notes"], row[key]["combined"]["notes"]
                if o != n:
                    print(f"   {title} {key}: {'; '.join(o) or 'ok'}  ->  {'; '.join(n) or 'ok'}")
                for k in ("projection", "pinned"):
                    if k in before[key] and k in row[key]:
                        keys = PROJ_KEYS if k == "projection" else PIN_KEYS
                        bo, bn = _problems(before[key][k], keys), _problems(row[key][k], keys)
                        if bo != bn:
                            print(f"   {title} {key} {k}: {'; '.join(bo) or 'ok'}  ->  {'; '.join(bn) or 'ok'}")
                        if k == "pinned" and before[key][k]["ends"] != row[key][k]["ends"]:
                            moved = [(o2, n2) for o2, n2 in zip(before[key][k]["ends"], row[key][k]["ends"]) if o2 != n2]
                            print(f"   {title} {key} pinned ends: " + ", ".join(f"{o2} -> {n2}" for o2, n2 in moved[:6]))
    if a.out:
        Path(a.out).write_text(json.dumps(result, indent=1, ensure_ascii=False), encoding="utf-8")
    return 0


if __name__ == "__main__":
    sys.exit(main())
