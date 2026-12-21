"""Score automatic source ticks only. Read the music in place and keep caches in a temporary directory."""
import argparse
import json
from pathlib import Path
import re
import tempfile

from parity_phase1 import REPO, run_rs
from stviz import analyze, config
from tools import drop_score


def score(folders, labels):
    marks = labels["combined"]
    files, missing, ambiguous = drop_score.find_files(folders, marks)
    print(f"{len(files)} recordings matched, {len(missing)} missing, {len(ambiguous)} ambiguous")
    if not files:
        raise SystemExit("No labelled recordings matched. No scores computed.")
    cfg = (REPO / "config.toml").read_text(encoding="utf8")
    trim = config.load(user=False)["timing"]["trim_silence"]
    results = {"Python": [], "Rust": []}
    mismatches = 0
    with tempfile.TemporaryDirectory() as td:
        root = Path(td).resolve()
        (root / "palettes.json").write_bytes((REPO / "palettes.json").read_bytes())
        for index, (title, path) in enumerate(files.items(), 1):
            test_cfg, count = re.subn(r"^songs_dir\s*=.*$", lambda _: "songs_dir = " + json.dumps(str(path.parent.resolve())),
                                    cfg, flags=re.M)
            if count != 1:
                raise RuntimeError("Expected one songs_dir in the test configuration")
            (root / "config.toml").write_text(test_cfg, encoding="utf8")
            # Both finders run without pins. Only the scoring step sees the reviewed marks.
            py = analyze.drop_part(analyze.listen(analyze.decode(str(path)), trim))["found"]
            rc, lines, err = run_rs(root, "timeline", {"song": path.stem, "points": 100})
            if rc or len(lines) != 1:
                raise RuntimeError(f"Rust failed on recording {index}: {lines} {err}")
            rs = lines[0]["found"]
            expected = drop_score.parse_marks(marks[title])
            for name, found in (("Python", py), ("Rust", rs)):
                predictions = [(d["tick"] / analyze.RATE, d["main"]) for d in found]
                results[name].append(drop_score.score(predictions, expected))
            for d in py:
                if d["reason"] is None:
                    del d["reason"]
            if py != rs:
                mismatches += 1
                print(f"Recording {index} differs. Python {py}, Rust {rs}", flush=True)
            else:
                print(f"{index}/{len(files)} matched ({len(rs)} drops)", flush=True)
    for name, rows in results.items():
        total = drop_score.total(rows)
        print(f"{name} source decisions: {total['main_ring']}/{total['main_marks']} main, "
              f"{total['main_extra']} extra main, {total['soft_ok']}/{total['soft_marks']} soft")
    return mismatches


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--songs", type=Path, action="append", required=True, help="Read-only audio folder. Repeat for each folder.")
    source = parser.add_mutually_exclusive_group()
    source.add_argument("--labels", type=Path, help="Existing frozen labels.json from tools/drop_score.py")
    source.add_argument("--settings", type=Path, help="Overlay config.toml marks with this WaveForm user.json")
    args = parser.parse_args()
    labels = json.loads(args.labels.read_text(encoding="utf8")) if args.labels else drop_score.labels_from(args.settings)
    raise SystemExit(int(score(args.songs, labels) > 0))
