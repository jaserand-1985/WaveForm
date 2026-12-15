r"""What each of the drop finder's optional rules does on the songs with marks: every rule switched off in turn, the
finder's own drops scored as tools/drop_score.py's source report scores them (one to one, 0.1 s, then main/soft), and
the drops the rule adds or takes away named (docs/AUDIO_TIMING_REVIEW.md 5).

    python tools\drop_rules.py --songs "D:\A" --songs "D:\B" --labels labels.json [--out rules.json]

Measured on the catalogue the rules were tuned on, these numbers say what each rule does there, not how it does on
songs it has not met: that needs songs marked by ear before the finder's output on them is looked at.
"""
from __future__ import annotations

import argparse
import json
import math
import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import drop_score as S  # noqa: E402
from drop_score import A, P, config  # noqa: E402

# Each rule as it is off: its switch, or the value it had before it (NEW_GAP was 8 s; a pre-drop always led its drop).
OFF = {"ARRIVAL_ONSET": False, "NEW_GAP": 8.0, "SOFT_RETURNS": False, "CHORUS_REPEAT": False, "RETURNS_INSIDE": False,
       "PRE_DARK": math.inf, "PLATEAU_ARRIVAL": False, "LIFTS": False}


def run(heards: dict, marks: dict) -> dict:
    """The finder's own drops on every song, scored: {"total": counts, "preds": {title: [(t, main, confidence, reason)]}}."""
    rows, preds = [], {}
    for title, h in heards.items():
        src = S.source_drops(h)
        p = [(a / A.RATE, main) for a, _, main, _, _ in src]
        preds[title] = [(round(a / A.RATE, 3), main, c, w) for a, _, main, c, w in src]
        rows.append(S.score(p, marks.get(title, [])))
    return {"total": S.total(rows), "preds": preds}


def confidence(preds: dict, marks: dict) -> dict:
    """Of the predictions of each kind and confidence: how many match a mark of their own kind."""
    out = {}
    for title, ps in preds.items():
        found = [{"t": t, "main": m, "confidence": c, "reason": w} for t, m, c, w in ps]
        for (c, ok, _), f in zip(S.flagged(found, marks.get(title, [])), found):
            k = f"{'main' if f['main'] else 'soft'} {c}"
            got = out.setdefault(k, [0, 0])
            got[0] += ok
            got[1] += 1
    return out


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--songs", action="append", required=True)
    ap.add_argument("--labels", required=True, help="frozen marks (tools/drop_score.py --labels)")
    ap.add_argument("--out")
    a = ap.parse_args()
    labels = json.loads(Path(a.labels).read_text(encoding="utf-8"))
    marks = {t: S.parse_marks(v) for t, v in labels["combined"].items()}
    files, missing, _ = S.find_files([Path(p) for p in a.songs], set(marks))
    trim = bool(config.load(user=False)["timing"]["trim_silence"])
    heards = {t: P.heard(str(p), trim) for t, p in files.items()}
    print(f"{len(heards)} songs; missing {', '.join(missing) or '-'}")
    base = run(heards, marks)
    report = {"all rules": {"total": base["total"], "confidence": confidence(base["preds"], marks)}}
    print(f"{'all rules':16s} {S.table(base['total'])}")
    for name, value in OFF.items():
        was = getattr(A, name)
        setattr(A, name, value)
        try:
            r = run(heards, marks)
        finally:
            setattr(A, name, was)
        drops = lambda res, t: {(x[0], x[1]) for x in res["preds"][t]}  # noqa: E731  (when and which kind; not how sure)
        added = {t: sorted(drops(base, t) - drops(r, t)) for t in heards}
        gone = {t: sorted(drops(r, t) - drops(base, t)) for t in heards}
        right = lambda t, x: any(abs(x[0] - m) <= S.TOL + 1e-9 and x[1] == mm for m, mm in marks.get(t, []))  # noqa: E731
        made = [(t, x[0], "main" if x[1] else "soft", "right" if right(t, x) else "not in the list") for t, xs in added.items() for x in xs]
        took = [(t, x[0], "main" if x[1] else "soft", "right" if right(t, x) else "not in the list") for t, xs in gone.items() for x in xs]
        report[name] = {"total": r["total"], "with_rule_only": made, "without_rule_only": took}
        print(f"{name + ' off':16s} {S.table(r['total'])}")
        for t, x, k, v in made:
            print(f"      with the rule only: {t} {x:.2f} {k} ({v})")
        for t, x, k, v in took:
            print(f"      without it only:    {t} {x:.2f} {k} ({v})")
    print("\nconfidence, all rules on (right = matched to a mark of its own kind):")
    for k, (ok, n) in sorted(report["all rules"]["confidence"].items()):
        print(f"   {k:12s} {n - ok:2d} of {n:2d} wrong")
    e = np.array(base["total"]["errors"]) * 1000
    print(f"signed timing error of matched drops: mean {e.mean():+.1f} ms, median {np.median(e):+.1f}, 90% within {np.percentile(np.abs(e), 90):.0f} ms")
    if a.out:
        Path(a.out).write_text(json.dumps(report, indent=1, ensure_ascii=False), encoding="utf-8")
    return 0


if __name__ == "__main__":
    sys.exit(main())
