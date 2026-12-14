r"""How well the drop finder does on its own, and whether a list by ear is honoured to the frame.

    python tools\drop_score.py                                    # the songs folder in the settings, config.toml's lists
    python tools\drop_score.py --songs "D:\A" --songs "D:\B"      # songs from several folders
    python tools\drop_score.py --settings "...\WaveForm\user.json" --labels labels.json --out after.json --compare before.json
    python tools\drop_score.py --only "Song,Song" --fps 60 --trace # only these, one rate, each candidate the finder weighed

Reference marks: config.toml [drops], overlaid by title with the drop lists of a settings file (an installed app's
user.json; an empty list there is "no drops"). Both are scored: "config" (config.toml's lists alone) and "combined".
--labels freezes them: the first run writes them there, later runs read them from there, so a before and an after are
scored against the same marks whatever the settings say meanwhile.

Automatic: every song analysed with no list (drops_at=None, find_drops=True): the labels never reach the finder.
Predictions and marks are matched one to one within 0.1 s, the nearest pairs first, and only then is main/soft compared.
Pinned: every song analysed with its combined list: each drop must start on the frame its time converts to, and each
main drop's ring must be born on the frame of its impact; a soft drop has no ring.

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
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT))
from stviz import analyze as A  # noqa: E402
from stviz import config  # noqa: E402
from stviz import preview as P  # noqa: E402

AUDIO = (".mp4", ".m4a", ".flac", ".mp3", ".wav")
TOL = 0.1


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
    """One to one, nearest pairs first, within tol seconds: [(prediction index, mark index)]."""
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
    """The frames the engine starts a drop's ring on (gl.hit_table's ring rows)."""
    from stviz import gl
    tab = gl.hit_table(f)
    return [int(round(float(r[0]))) for r in tab if r[2] > 0]


def pinned_check(f, marks) -> dict:
    """Each pinned drop on the frame its time converts to, each main ring born on its impact's frame, no ring on a soft
    drop; and where each section ends."""
    fps, out = f.fps, dict(drops=0, moved=0, ring_off=0, ring_missing=0, soft_ring=0, ends=[], notes=[])
    rings = ring_frames(f)
    starts = [a for a, _ in f.drops]
    for t, main in marks:
        want = int(np.floor(t * fps + 0.5))
        got = min(starts, key=lambda a: abs(a - t)) if starts else None
        if got is None or abs(got - t) > 0.2:
            continue                                            # outside the song (or ignored there): not a frame question
        out["drops"] += 1
        a = int(np.floor(got * fps + 0.5))
        if a != want or abs(got - t) > 0.5 / fps + 1e-6:
            out["moved"] += 1
            out["notes"].append(f"{t:.3f} starts at {got:.3f}")
        near = [r for r in rings if abs(r - a) <= round(0.06 * fps)]
        if main:
            if not near:
                out["ring_missing"] += 1
                out["notes"].append(f"{t:.2f} main has no ring")
            elif min(abs(r - a) for r in near) != 0:
                out["ring_off"] += 1
                out["notes"].append(f"{t:.2f} ring {min(near, key=lambda r: abs(r - a)) - a:+d} frames from its impact")
        elif any(r == a for r in rings):
            out["soft_ring"] += 1
            out["notes"].append(f"ring on the soft drop {t:.2f}")
    out["ends"] = [[round(a, 3), round(b, 3)] for a, b in f.drops]
    return out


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
    result = {"labels": labels, "missing": missing, "ambiguous": ambiguous, "songs": {}, "seconds": {}}
    for title, path in found.items():
        t0 = time.time()
        # one listening for every rate and list: the engine's own, kept in .cache (stviz.preview.heard) unless --fresh
        h = A.listen(A.decode(str(path)), trim) if a.fresh else P.heard(str(path), trim)
        row = result["songs"][title] = {"heldout": heldout(title)}
        trace = [] if a.trace else None
        auto = A.drop_part(h, None, True, **({"trace": trace} if trace is not None else {}))
        pinned = None if a.no_pinned else A.drop_part(h, labels["combined"][title], True)
        for fps in rates:
            f = A.with_drops(h, part=auto, fps=fps)
            preds = [(float(s), bool(main)) for s, _, main in auto["events"]]
            row[str(fps)] = {"preds": preds, **{k: score(preds, marks[k].get(title, [])) for k in ("config", "combined")}}
            if "found" in auto:
                row[str(fps)]["found"] = auto["found"]
            if trace:
                row[str(fps)]["trace"] = trace
            if pinned is not None:
                row[str(fps)]["pinned"] = pinned_check(A.with_drops(h, part=pinned, fps=fps), marks["combined"][title])
        result["seconds"][title] = round(time.time() - t0, 2)
        line = "; ".join(f"{fps}: " + ("; ".join(row[str(fps)]["combined"]["notes"]) or "ok") for fps in rates)
        pin = "; ".join(f"{fps} pinned: " + "; ".join(row[str(fps)]["pinned"]["notes"]) for fps in rates
                        if not a.no_pinned and row[str(fps)]["pinned"]["notes"])
        clean = not pin and not any(row[str(fps)]["combined"]["notes"] for fps in rates)
        print(f"{'  ' if clean else '!!'} {title:28s} {line}{'  | ' + pin if pin else ''}", flush=True)
        if a.trace:                                              # rates share one analysis: the trace once
            near = [t for t, _ in marks["combined"].get(title, [])] + [t for t, _ in row[str(rates[0])]["preds"]]
            for c in row[str(rates[0])].get("trace", []):
                if c["what"] != "candidate" or any(abs(c["t"] - x) <= 1.5 for x in near):
                    print("      " + "  ".join(f"{k}={v}" for k, v in c.items() if v is not None))

    print()
    for fps in rates:
        for kind in ("config", "combined"):
            for part, keep in (("all", lambda r: True), ("tuning", lambda r: not r["heldout"]), ("held-out", lambda r: r["heldout"])):
                rows = [r[str(fps)][kind] for r in result["songs"].values() if keep(r)]
                if rows:
                    print(f"{fps} fps, {kind:8s} {part:8s} {len(rows):2d} songs: {table(total(rows))}")
        for part, keep in (("tuning", lambda r: not r["heldout"]), ("held-out", lambda r: r["heldout"])):
            f = [x for t, r in result["songs"].items() if keep(r) and "found" in r[str(fps)]
                 for x in flagged(r[str(fps)]["found"], marks["combined"].get(t, []))]
            for c in ("strong", "check"):
                got = [x for x in f if x[0] == c]
                print(f"{fps} fps, {part:8s} {c:6s}: {sum(not ok for _, ok, _ in got)} of {len(got)} wrong"
                      + (f"  ({', '.join(sorted({w for _, _, w in got}))})" if c == "check" and got else ""))
        if not a.no_pinned:
            p = [r[str(fps)]["pinned"] for r in result["songs"].values()]
            print(f"{fps} fps, pinned: {sum(x['drops'] for x in p)} drops, {sum(x['moved'] for x in p)} not on their own frame, "
                  f"{sum(x['ring_off'] for x in p)} main rings off their impact's frame, {sum(x['ring_missing'] for x in p)} main "
                  f"without a ring, {sum(x['soft_ring'] for x in p)} soft drops with a ring")
        print()
    if a.compare and Path(a.compare).is_file():
        old = json.loads(Path(a.compare).read_text(encoding="utf-8"))
        print("Changed since", a.compare)
        for title, row in result["songs"].items():
            before = old.get("songs", {}).get(title)
            for fps in rates:
                if before is None or str(fps) not in before:
                    continue
                o, n = before[str(fps)]["combined"]["notes"], row[str(fps)]["combined"]["notes"]
                if o != n:
                    print(f"   {title} {fps}: {'; '.join(o) or 'ok'}  ->  {'; '.join(n) or 'ok'}")
    if a.out:
        Path(a.out).write_text(json.dumps(result, indent=1, ensure_ascii=False), encoding="utf-8")
    return 0


if __name__ == "__main__":
    sys.exit(main())
